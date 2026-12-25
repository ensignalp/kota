// Kota — sağlayıcı ayrıntısındaki istatistik bloğu: haftalık pay çubuğu ve
// token / maliyet / hız / model kutucukları (yerel loglardan).

import Cairo from 'cairo';
import Clutter from 'gi://Clutter';
import Pango from 'gi://Pango';
import St from 'gi://St';

import {parseTime} from './i18n.js';
import {liveLabel} from './live.js';
import {paceOf, progressLine} from './progress.js';
import {paceText} from './summary.js';
import {VERTICAL, hexToRgba, ink, label, miniBars, ringColor} from './widgets.js';

const PALETTE = ['#5b9cff', '#d97757', '#3fb950', '#b18cff', '#e3b341', '#ff7b72'];

function pctOf(v) {
    const m = String(v).match(/(\d+(?:[.,]\d+)?)\s*%/);
    return m ? Number(m[1].replace(',', '.')) : null;
}

/** Yuvarlak uçlu, renkli parçalı yatay çubuk. `parts`: [{value, color}] */
function segmentBar(parts, {height = 8} = {}) {
    const area = new St.DrawingArea({x_expand: true, height, style_class: 'kota-segbar'});
    const total = parts.reduce((a, p) => a + Math.max(0, p.value), 0) || 1;
    area.connect('repaint', a => {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        const r = h / 2;
        // Tüm çubuğu yuvarlak bir maskeye kırp.
        cr.newSubPath();
        cr.arc(w - r, r, r, -Math.PI / 2, Math.PI / 2);
        cr.arc(r, r, r, Math.PI / 2, Math.PI * 1.5);
        cr.closePath();
        cr.clip();
        cr.setSourceRGBA(...ink(0.09));
        cr.paint();
        let x = 0;
        const gap = parts.length > 1 ? 2 * (h / height) : 0;
        parts.forEach((p, i) => {
            const pw = (Math.max(0, p.value) / total) * w;
            if (pw <= 0)
                return;
            cr.rectangle(x, 0, Math.max(0, pw - (i < parts.length - 1 ? gap : 0)), h);
            cr.setSourceRGBA(...hexToRgba(p.color));
            cr.fill();
            x += pw;
        });
        // Üst parlaklık (ilerleme çizgileriyle aynı)
        const gloss = new Cairo.LinearGradient(0, 0, 0, h);
        gloss.addColorStopRGBA(0, 1, 1, 1, 0.22);
        gloss.addColorStopRGBA(0.5, 1, 1, 1, 0);
        cr.setSource(gloss);
        cr.paint();
        cr.$dispose();
    });
    return area;
}

/** Renkli nokta + metin satırları (çubuğun açıklaması). */
function legend(items) {
    const box = new St.BoxLayout({style_class: 'kota-legend', x_expand: true});
    for (const it of items) {
        const row = new St.BoxLayout({style_class: 'kota-legend-item'});
        row.add_child(new St.Widget({style_class: 'kota-legend-dot', style: `background-color: ${it.color};`,
            y_align: Clutter.ActorAlign.CENTER}));
        row.add_child(label(it.text, 'kota-legend-text'));
        box.add_child(row);
    }
    return box;
}

/** Küçük istatistik kutucuğu: başlık, büyük değer, alt satır, isteğe bağlı grafik. */
function tile(title, value, sub = '', extra = null) {
    const t = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-stat', x_expand: true});
    const top = new St.BoxLayout({x_expand: true});
    top.add_child(label(title, 'kota-stat-title', {x_expand: true}));
    if (extra?.corner) {
        extra.corner.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;
        top.add_child(extra.corner);
    }
    t.add_child(top);
    const mid = new St.BoxLayout({x_expand: true, style_class: 'kota-stat-mid'});
    mid.add_child(label(value, `kota-stat-value ${extra?.valueClass ?? ''}`, {x_expand: true, y_align: Clutter.ActorAlign.END}));
    if (extra?.side)
        mid.add_child(extra.side);
    t.add_child(mid);
    if (extra?.bar)
        t.add_child(extra.bar);
    if (sub)
        t.add_child(typeof sub === 'function'
            ? liveLabel(sub, `kota-stat-sub ${extra?.subClass ?? ''}`)
            : label(sub, `kota-stat-sub ${extra?.subClass ?? ''}`));
    return t;
}

/** Kutucukları ikişerli, eşit genişlikte satırlara dizer. */
function grid(tiles) {
    const box = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-stats', x_expand: true});
    for (let i = 0; i < tiles.length; i += 2) {
        const row = new St.BoxLayout({x_expand: true, style_class: 'kota-stat-row'});
        row.layout_manager.homogeneous = true;
        row.add_child(tiles[i]);
        // Tek kalan kutucuk satırın tamamını kaplar.
        if (tiles[i + 1])
            row.add_child(tiles[i + 1]);
        box.add_child(row);
    }
    return box;
}

function weeklyShares(p) {
    return (p.details ?? []).filter(d => d.id.startsWith('weekly_share:'))
        .map((d, i) => ({label: d.label, value: pctOf(d.value) ?? 0, color: PALETTE[i % PALETTE.length]}))
        .filter(x => x.value > 0);
}

/**
 * Limit pencereleri ve haftalık pay, özet kutucukları biçiminde
 * (Görünüm → Limit görünümü → Kutucuklar). Gösterilecek bir şey yoksa `null`.
 * @param {object} p sağlayıcı raporu
 * @param {import('./i18n.js').Strings} s
 * @param {object} o
 * @param {boolean} o.remaining kalan yüzdeyi göster
 * @param {boolean} o.showPace tempo iğnesi
 */
export function windowTiles(p, s, {remaining = false, showPace = true} = {}) {
    const tiles = [];
    for (const w of p.windows ?? []) {
        const shown = remaining ? Math.max(0, 100 - w.used_percent) : w.used_percent;
        const sev = p.stale || w.estimated ? 'kota-sev-stale' : `kota-sev-${w.severity}`;
        const pace = showPace && !p.stale ? paceOf(w) : null;
        const paceNote = pace !== null ? paceText(s, w) : '';
        const withPace = t => [t, paceNote].filter(Boolean).join(' · ');
        // Sağ üstte yenilenmeye kalan süre (uyarı alt satırdayken de görünsün).
        const resetMs = parseTime(w.resets_at);
        const counting = !p.stale && resetMs > Date.now();
        let sub = paceNote;
        let subClass = '';
        if (w.exhausts_at && !p.stale) {
            sub = s.exhausts(w.exhausts_at);
            subClass = 'kota-warn-text';
        } else if (p.stale && p.fetched_at) {
            sub = withPace(s.asOf(p.fetched_at));
        } else if (w.resets_at) {
            sub = () => withPace(counting ? s.resets(w.resets_at) : s.resetsIn(w.resets_at));
        }
        const corner = counting
            ? liveLabel(() => `⟳ ${s.countdown((resetMs - Date.now()) / 1000).join(' ').trim()}`, 'kota-stat-side kota-stat-reset')
            : null;
        tiles.push(tile(s.windowLabel(w), `${s.percent(shown, w.estimated)}${remaining ? ` ${s.t('left')}` : ''}`, sub, {
            valueClass: sev,
            subClass,
            corner,
            bar: progressLine({fraction: w.used_percent / 100, color: ringColor(p.id, w, p.stale), pace, height: 6,
                key: `tile|${p.id}|${w.id}`}),
        }));
    }
    const shares = weeklyShares(p);
    if (shares.length) {
        const top = shares.reduce((a, b) => (b.value > a.value ? b : a));
        const rest = shares.filter(x => x !== top).map(x => `${x.label} ${s.percent(x.value)}`).join(' · ');
        tiles.push(tile(s.t('weekly_share'), top.label, rest || s.percent(top.value), {
            side: label(s.percent(top.value), 'kota-stat-side'),
            bar: segmentBar(shares, {height: 6}),
        }));
    }
    return tiles.length ? grid(tiles) : null;
}

/**
 * Sağlayıcının istatistik bloğu; gösterilecek bir şey yoksa `null`.
 * @param {object} p sağlayıcı raporu
 * @param {import('./i18n.js').Strings} s
 * @param {string} accent grafik rengi
 */
export function statsBlock(p, s, accent, {shares: withShares = true} = {}) {
    const box = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-stats', x_expand: true});
    let any = false;

    // Haftalık pay (Claude Code / Sohbet / Cowork…)
    const shares = withShares ? weeklyShares(p) : [];
    if (shares.length) {
        const sec = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-stat-share', x_expand: true});
        sec.add_child(label(s.t('weekly_share'), 'kota-stat-title'));
        sec.add_child(segmentBar(shares));
        sec.add_child(legend(shares.map(x => ({color: x.color, text: `${x.label} ${s.percent(x.value)}`}))));
        box.add_child(sec);
        any = true;
    }

    const l = p.local;
    const tiles = [];
    if (l) {
        const today = l.today?.total ?? 0;
        const win = l.window?.total ?? 0;
        if (today || win) {
            const bar = win && today ? progressLine({fraction: Math.min(1, win / today), color: accent, height: 4}) : null;
            tiles.push(tile(s.t('stat_tokens'), s.tokens(today),
                win ? `${s.t('stat_session')} ${s.tokens(win)}` : s.t('stat_today'), {bar}));
        }
        const hasCost = l.cost_today !== null && l.cost_today !== undefined;
        if (hasCost || l.unpriced_today) {
            const sub = [];
            if (l.cost_window !== null && l.cost_window !== undefined)
                sub.push(`${s.t('stat_session')} ${s.usd(l.cost_window)}`);
            if (l.unpriced_today)
                sub.push(s.fmt('cost_unpriced', {n: s.tokens(l.unpriced_today)}));
            const t = tile(s.t('stat_cost'), hasCost ? s.usd(l.cost_today) : '—', sub.join(' · ') || s.t('stat_today'));
            // Üzerine gelince tahminin ne olduğunu açıkla.
            t.reactive = true;
            t.track_hover = true;
            const subLabel = t.get_last_child();
            const original = subLabel.text;
            t.connect('notify::hover', () => {
                subLabel.text = t.hover ? s.t('cost_hint_short') : original;
            });
            tiles.push(t);
        }
        const hourly = (l.hourly ?? []).slice(-12);
        if (l.burn || hourly.some(v => v > 0)) {
            const value = l.burn ? `${s.tokens(Math.round(l.burn.tokens_per_minute))}${s.t('per_min')}` : '—';
            const sub = l.burn?.cost_per_hour !== null && l.burn?.cost_per_hour !== undefined
                ? `${s.usd(l.burn.cost_per_hour)}${s.t('per_hour')} · ${s.fmt('burn_window', {n: l.burn.minutes})}`
                : s.t('stat_last12');
            tiles.push(tile(s.t('stat_burn'), value, sub,
                {side: hourly.length ? miniBars(hourly, {height: 20, barWidth: 3, gap: 2, accent}) : null}));
        }
        const models = (l.top_models ?? []).filter(m => m.total > 0);
        if (models.length) {
            const parts = models.map((m, i) => ({value: m.total, color: PALETTE[i % PALETTE.length]}));
            const total = models.reduce((a, m) => a + m.total, 0);
            const top = models[0];
            tiles.push(tile(s.t('stat_models'), top.model.replace(/^claude-/, ''),
                models.length > 1
                    ? models.slice(1).map(m => `${m.model.replace(/^claude-/, '')} ${s.percent((m.total / total) * 100)}`).join(' · ')
                    : s.percent(100),
                {bar: segmentBar(parts, {height: 4})}));
        }
    }
    if (tiles.length) {
        box.add_child(grid(tiles));
        any = true;
    }
    return any ? box : null;
}
