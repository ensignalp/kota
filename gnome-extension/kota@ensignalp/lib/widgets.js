// Kota — çizim yardımcıları: logolar, halka göstergeler, çubuk grafikler.

import Cairo from 'cairo';
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {animatedFraction} from './anim.js';

/** Logosu olan sağlayıcılar (icons/providers/<id>.svg ve <id>-symbolic.svg). */
const ICONS = new Set(['claude', 'codex', 'gemini', 'copilot', 'deepseek', 'openrouter', 'moonshot', 'zai',
    'siliconflow', 'openai', 'anthropic', 'antigravity']);

/** Ajan türü → logo. */
const AGENT_ICON = {claude: 'claude', codex: 'codex', gemini: 'gemini', copilot: 'copilot', kimi: 'moonshot',
    agy: 'antigravity', antigravity: 'antigravity'};

/** Halkalar için marka renkleri (koyu zeminde okunur tonlar). */
export const BRAND = {
    claude: '#d97757', codex: '#5b9cff', gemini: '#7b8cff', copilot: '#b18cff', deepseek: '#5b7bff',
    openrouter: '#8f9bff', moonshot: '#e6e6e6', zai: '#4d8dff', siliconflow: '#8a63ff', openai: '#19c37d',
    anthropic: '#d4a27f', antigravity: '#4f8cff',
};

const SEVERITY = {warning: '#f5a623', critical: '#ff5a4f', stale: '#7d8590'};

export const VERTICAL = Clutter.Orientation.VERTICAL;

export function hasIcon(id) {
    return ICONS.has(id);
}

export function agentIconId(kind) {
    return AGENT_ICON[kind] ?? null;
}

const gicons = new Map();

/** Phosphor simgeleri (MIT, icons/phosphor/): `ph-<ad>-symbolic.svg`, tema rengine boyanır. */
const PH_DIR = GLib.build_filenamev([
    GLib.path_get_dirname(GLib.path_get_dirname(GLib.filename_from_uri(import.meta.url)[0])), 'icons', 'phosphor']);

export function phGicon(name) {
    const key = `ph:${name}`;
    if (!gicons.has(key))
        gicons.set(key, Gio.icon_new_for_string(GLib.build_filenamev([PH_DIR, `ph-${name}-symbolic.svg`])));
    return gicons.get(key);
}

/** Phosphor simgesi (ör. `gear`, `arrow-clockwise`, `folder-open`). */
export function phIcon(name, size = 14, styleClass = '') {
    return new St.Icon({gicon: phGicon(name), icon_size: size, style_class: styleClass});
}

/** Eklenti kapatılırken çağrılır: önbellekte nesne kalmasın. */
export function clearIconCache() {
    gicons.clear();
}

/** Sağlayıcı logosu; `colored` false ise tema rengine boyanan sembolik sürüm. */
export function providerGicon(extPath, id, colored) {
    const key = `${id}:${colored}`;
    if (!gicons.has(key)) {
        const file = colored ? `${id}.svg` : `${id}-symbolic.svg`;
        gicons.set(key, Gio.icon_new_for_string(GLib.build_filenamev([extPath, 'icons', 'providers', file])));
    }
    return gicons.get(key);
}

/** Logo ya da (yoksa) baş harfli rozet. */
export function providerIcon(extPath, id, {colored = true, size = 16, name = id, styleClass = ''} = {}) {
    if (id && hasIcon(id))
        return new St.Icon({gicon: providerGicon(extPath, id, colored), icon_size: size, style_class: styleClass});
    return new St.Label({
        text: (name || '?').slice(0, 1).toUpperCase(),
        style_class: `kota-letter ${styleClass}`,
        style: `font-size: ${Math.round(size * 0.7)}px; min-width: ${size}px; min-height: ${size}px;`,
        x_align: Clutter.ActorAlign.CENTER,
        y_align: Clutter.ActorAlign.CENTER,
    });
}

export function hexToRgba(hex, alpha = 1) {
    const m = String(hex).replace('#', '').match(/^([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i);
    if (!m)
        return [1, 1, 1, alpha];
    return [parseInt(m[1], 16) / 255, parseInt(m[2], 16) / 255, parseInt(m[3], 16) / 255, alpha];
}

/** Limite duyarlı renk durakları: (doluluk %, renk). */
const USAGE_STOPS = [[0, '#3fb950'], [50, '#3fb950'], [70, '#e3b341'], [85, '#f0883e'], [95, '#ff5a4f']];

let barMode = 'usage';
let light = false;

/** Açık tema: Cairo çizimleri ve satır içi renkler koyu mürekkep kullanır. */
export function setLight(v) {
    light = Boolean(v);
}

export function isLight() {
    return light;
}

/** Temaya göre yarı saydam mürekkep [r, g, b, a] (koyu temada beyaz, açıkta siyah). */
export function ink(alpha) {
    return light ? [0, 0, 0, alpha * 0.9] : [1, 1, 1, alpha];
}

export function inkCss(alpha) {
    const [r, g, b, a] = ink(alpha);
    return `rgba(${r * 255}, ${g * 255}, ${b * 255}, ${a.toFixed(3)})`;
}

/** 'usage' (yeşil → kırmızı) ya da 'brand' (marka rengi, eşikte turuncu/kırmızı). */
export function setBarMode(mode) {
    barMode = mode === 'brand' ? 'brand' : 'usage';
}

/** Doluluğa göre yeşil → sarı → turuncu → kırmızı arası renk. */
export function usageColor(percent) {
    const v = Math.max(0, Math.min(100, percent ?? 0));
    for (let i = 1; i < USAGE_STOPS.length; i++) {
        const [p1, c1] = USAGE_STOPS[i];
        if (v <= p1) {
            const [p0, c0] = USAGE_STOPS[i - 1];
            const t = p1 === p0 ? 1 : (v - p0) / (p1 - p0);
            const a = hexToRgba(c0), b = hexToRgba(c1);
            const hex = k => Math.round((a[k] + (b[k] - a[k]) * t) * 255).toString(16).padStart(2, '0');
            return `#${hex(0)}${hex(1)}${hex(2)}`;
        }
    }
    return USAGE_STOPS[USAGE_STOPS.length - 1][1];
}

/** Pencere için halka/çubuk rengi. */
export function ringColor(providerId, w, stale) {
    if (stale || w?.estimated)
        return SEVERITY.stale;
    if (barMode === 'usage' && w)
        return usageColor(w.used_percent);
    if (w?.severity === 'critical')
        return SEVERITY.critical;
    if (w?.severity === 'warning')
        return SEVERITY.warning;
    return BRAND[providerId] ?? '#5b9cff';
}

/**
 * Yüzde halkası. `fraction` 0–1; `null` ise yalnız iz (veri yok).
 * Ortasına `child` (logo) konur. `key` verilirse değer değişince yumuşakça kayar.
 */
export function ring({size = 56, thickness = 4, fraction = null, color = '#5b9cff', child = null, dashed = false, key = null}) {
    const bin = new St.Widget({
        layout_manager: new Clutter.BinLayout(),
        width: size,
        height: size,
        y_align: Clutter.ActorAlign.CENTER,
    });
    const area = new St.DrawingArea({width: size, height: size});
    const shown = animatedFraction(area, fraction === null ? null : key, fraction ?? 0);
    area.connect('repaint', a => {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        const scale = w / size;
        const lw = thickness * scale;
        const r = Math.min(w, h) / 2 - lw / 2 - 0.5;
        cr.setLineCap(Cairo.LineCap.ROUND);
        cr.setLineWidth(lw);
        cr.setSourceRGBA(...ink(0.1));
        if (dashed)
            cr.setDash([3 * scale, 3 * scale], 0);
        cr.arc(w / 2, h / 2, r, 0, 2 * Math.PI);
        cr.stroke();
        if (fraction !== null && fraction > 0) {
            cr.setDash([], 0);
            const [cR, cG, cB, cA] = hexToRgba(color);
            cr.setSourceRGBA(cR, cG, cB, cA);
            const f = Math.min(1, Math.max(0.012, shown()));
            cr.arc(w / 2, h / 2, r, -Math.PI / 2, -Math.PI / 2 + f * 2 * Math.PI);
            cr.stroke();
        }
        cr.$dispose();
    });
    bin.add_child(area);
    if (child) {
        child.x_align = Clutter.ActorAlign.CENTER;
        child.y_align = Clutter.ActorAlign.CENTER;
        bin.add_child(child);
    }
    return bin;
}

/** Kutucuktaki küçük çubuklar (son N saat). Son çubuk vurgu renginde. */
export function miniBars(values, {height = 22, barWidth = 3, gap = 2, accent = '#f5a623'} = {}) {
    const box = new St.BoxLayout({style: `spacing: ${gap}px;`, y_align: Clutter.ActorAlign.END});
    const max = Math.max(1, ...values);
    values.forEach((v, i) => {
        const hpx = v > 0 ? Math.max(3, Math.round((v / max) * height)) : 2;
        const last = i === values.length - 1;
        box.add_child(new St.Widget({
            width: barWidth,
            height: hpx,
            y_align: Clutter.ActorAlign.END,
            style: `background-color: ${last && v > 0 ? accent : inkCss(0.45)}; border-radius: 1px;`,
        }));
    });
    return box;
}

export function label(text, styleClass = '', props = {}) {
    return new St.Label({text: String(text ?? ''), style_class: styleClass, y_align: Clutter.ActorAlign.CENTER, ...props});
}

/** Simgeli yuvarlak düğme (`iconName`: Phosphor simge adı). */
export function iconButton(iconName, accessibleName, onClick, styleClass = 'kota-icon-btn') {
    const b = new St.Button({
        style_class: styleClass,
        can_focus: true,
        accessible_name: accessibleName,
        child: phIcon(iconName, 14),
        y_align: Clutter.ActorAlign.CENTER,
    });
    b.connect('clicked', onClick);
    return b;
}

/** Başlıklı kart. Dönüş: {card, body, right} */
export function card(title, rightText = '') {
    const c = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-card', x_expand: true});
    const head = new St.BoxLayout({style_class: 'kota-card-head', x_expand: true});
    const titleLabel = label(title, 'kota-card-title', {x_expand: true});
    head.add_child(titleLabel);
    const right = label(rightText, 'kota-card-right');
    head.add_child(right);
    c.add_child(head);
    const body = new St.BoxLayout({orientation: VERTICAL, x_expand: true, style_class: 'kota-card-body'});
    c.add_child(body);
    return {card: c, body, right, head, title: titleLabel};
}

/**
 * Panel için iki çubuklu gösterge (üstte kısa pencere, altta uzun pencere).
 * `bars`: [{fraction, color}] — `fraction` null ise yalnız iz çizilir.
 */
export function meter(bars, {size = 16} = {}) {
    const area = new St.DrawingArea({width: size, height: size, y_align: Clutter.ActorAlign.CENTER,
        style_class: 'kota-meter'});
    area.connect('repaint', a => {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        const k = w / size;
        const barH = 4.2 * k;
        const gap = 2.6 * k;
        const total = barH * bars.length + gap * Math.max(0, bars.length - 1);
        const top = (h - total) / 2;
        const pad = 1 * k;
        const width = w - 2 * pad;
        const rounded = (x0, y0, ww, hh) => {
            const rr = Math.min(hh, ww) / 2;
            cr.newSubPath();
            cr.arc(x0 + ww - rr, y0 + rr, rr, -Math.PI / 2, Math.PI / 2);
            cr.arc(x0 + rr, y0 + rr, rr, Math.PI / 2, Math.PI * 1.5);
            cr.closePath();
        };
        bars.forEach((bar, i) => {
            const y0 = top + i * (barH + gap);
            rounded(pad, y0, width, barH);
            cr.setSourceRGBA(...ink(bar.fraction === null ? 0.22 : 0.3));
            cr.fill();
            if (bar.fraction !== null && bar.fraction > 0) {
                const fw = Math.max(barH, width * Math.min(1, bar.fraction));
                rounded(pad, y0, fw, barH);
                cr.setSourceRGBA(...hexToRgba(bar.color));
                cr.fill();
            }
        });
        cr.$dispose();
    });
    return area;
}

/**
 * Spline + alan grafiği (etkinlik kartı).
 *
 * Birinci seri (varsayılan) degrade dolgulu alan ve eşit aralıklı noktalarla,
 * `axis: 'right'` seriler kendi ölçeğinde dolgusuz yumuşak çizgi (spline)
 * olarak çizilir. Silik yatay kılavuzlar ve iki yanda ölçek etiketleri;
 * çizgilerin altında hafif bir parıltı; üzerine gelince dikey çizgi.
 *
 * @param {Array<{values: number[], color: string, fill?: boolean, axis?: 'left'|'right'}>} series
 * @param {object} o
 * @param {number} [o.height] etiketler dahil yükseklik
 * @param {(i: number|null) => void} [o.onHover] üzerine gelinen nokta (null: ayrıldı)
 * @param {(i: number) => string} [o.label] işaretli noktanın alt etiketi
 * @param {number} [o.markers] işaret sayısı
 * @param {(v: number) => string} [o.formatLeft] sol ölçek etiketi
 * @param {(v: number) => string} [o.formatRight] sağ ölçek etiketi
 */
export function lineChart(series, {height = 140, onHover = null, label = null, markers = 7,
    formatLeft = null, formatRight = null} = {}) {
    const n = Math.max(0, ...series.map(s => s.values.length));
    const area = new St.DrawingArea({x_expand: true, height, reactive: true, track_hover: true,
        style_class: 'kota-linechart'});
    let hover = null;
    const axisOf = s => s.axis ?? 'left';
    const maxOf = axis => Math.max(1e-9, ...series.filter(s => axisOf(s) === axis).flatMap(s => s.values));
    const hasRight = series.some(s => axisOf(s) === 'right');
    const m = Math.min(markers, n);
    const marks = m <= 1 ? [n - 1] : [...new Set(Array.from({length: m}, (_, j) => Math.round((j * (n - 1)) / (m - 1))))];

    const index = x => {
        const [w] = area.get_size();
        if (n <= 1 || w <= 0)
            return 0;
        return Math.max(0, Math.min(n - 1, Math.round((x / w) * (n - 1))));
    };
    area.connect('motion-event', (a, ev) => {
        const [sx, sy] = ev.get_coords();
        const [ok, lx] = a.transform_stage_point(sx, sy);
        if (!ok)
            return Clutter.EVENT_PROPAGATE;
        const i = index(lx);
        if (i !== hover) {
            hover = i;
            a.queue_repaint();
            onHover?.(i);
        }
        return Clutter.EVENT_PROPAGATE;
    });
    area.connect('notify::hover', a => {
        if (!a.hover && hover !== null) {
            hover = null;
            a.queue_repaint();
            onHover?.(null);
        }
    });

    area.connect('repaint', a => {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        const k = h / height;
        const labelsH = label ? 20 * k : 4 * k;
        const top = 8 * k;
        const ph = h - top - labelsH;
        // Ölçek etiketleri çizim alanının dışındaki kenar boşluklarında durur.
        cr.selectFontFace('Sans', Cairo.FontSlant.NORMAL, Cairo.FontWeight.BOLD);
        cr.setFontSize(9 * k);
        const leftText = q => formatLeft?.(maxOf('left') * q) ?? '';
        const rightText = q => (formatRight && hasRight ? formatRight(maxOf('right') * q) : '');
        const widest = f => Math.max(0, ...[1, 2 / 3, 1 / 3].map(q => cr.textExtents(f(q)).width));
        const padL = formatLeft ? widest(leftText) + 8 * k : 5 * k;
        const padR = formatRight && hasRight ? widest(rightText) + 8 * k : 5 * k;
        const x = i => (n <= 1 ? (padL + w - padR) / 2 : padL + (i / (n - 1)) * (w - padL - padR));
        const yOf = axis => {
            const mx = maxOf(axis);
            return v => top + ph - (Math.max(0, v) / mx) * ph;
        };
        // Silik kılavuzlar (üst, 2/3, 1/3, taban); etiketler kılavuzla aynı hizada, kenarda.
        for (const q of [1, 2 / 3, 1 / 3, 0]) {
            const gy = Math.round(top + ph * (1 - q)) + 0.5;
            cr.setLineWidth(1 * k);
            cr.setSourceRGBA(...ink(q === 0 ? 0.14 : 0.06));
            cr.moveTo(padL, gy);
            cr.lineTo(w - padR, gy);
            cr.stroke();
            if (q === 0)
                continue;
            cr.setSourceRGBA(...ink(0.45));
            const lt = leftText(q);
            if (lt) {
                const ext = cr.textExtents(lt);
                cr.moveTo(padL - ext.width - 5 * k, gy + ext.height / 2);
                cr.showText(lt);
            }
            const rt = rightText(q);
            if (rt) {
                const ext = cr.textExtents(rt);
                cr.moveTo(w - padR + 5 * k, gy + ext.height / 2);
                cr.showText(rt);
            }
        }
        // Monoton kübik eğri (Fritsch–Carlson): tepe aşımı yok, sıfırın altına inmez.
        const path = pts => {
            const c = pts.length;
            cr.moveTo(pts[0][0], pts[0][1]);
            if (c === 1)
                return;
            const d = [], t = [];
            for (let i = 0; i < c - 1; i++)
                d.push((pts[i + 1][1] - pts[i][1]) / (pts[i + 1][0] - pts[i][0] || 1));
            t.push(d[0]);
            for (let i = 1; i < c - 1; i++)
                t.push(d[i - 1] * d[i] <= 0 ? 0 : (d[i - 1] + d[i]) / 2);
            t.push(d[c - 2]);
            for (let i = 0; i < c - 1; i++) {
                if (d[i] === 0) {
                    t[i] = 0;
                    t[i + 1] = 0;
                    continue;
                }
                const a2 = t[i] / d[i], b2 = t[i + 1] / d[i];
                const s2 = a2 * a2 + b2 * b2;
                if (s2 > 9) {
                    const tau = 3 / Math.sqrt(s2);
                    t[i] = tau * a2 * d[i];
                    t[i + 1] = tau * b2 * d[i];
                }
            }
            for (let i = 0; i < c - 1; i++) {
                const dx = (pts[i + 1][0] - pts[i][0]) / 3;
                cr.curveTo(pts[i][0] + dx, pts[i][1] + t[i] * dx, pts[i + 1][0] - dx,
                    pts[i + 1][1] - t[i + 1] * dx, pts[i + 1][0], pts[i + 1][1]);
            }
        };
        series.forEach((s, si) => {
            const y = yOf(axisOf(s));
            const pts = s.values.map((v, i) => [x(i), y(v)]);
            if (!pts.length)
                return;
            const [r, g, b] = hexToRgba(s.color);
            const isArea = s.fill ?? axisOf(s) === 'left';
            if (isArea) {
                path(pts);
                cr.lineTo(pts[pts.length - 1][0], top + ph);
                cr.lineTo(pts[0][0], top + ph);
                cr.closePath();
                const grad = new Cairo.LinearGradient(0, top, 0, top + ph);
                grad.addColorStopRGBA(0, r, g, b, isLight() ? 0.32 : 0.45);
                grad.addColorStopRGBA(0.6, r, g, b, isLight() ? 0.10 : 0.14);
                grad.addColorStopRGBA(1, r, g, b, 0);
                cr.setSource(grad);
                cr.fill();
            }
            cr.setLineJoin(Cairo.LineJoin.ROUND);
            cr.setLineCap(Cairo.LineCap.ROUND);
            // Parıltı: geniş ve saydam bir alt çizgi
            path(pts);
            cr.setLineWidth(6 * k);
            cr.setSourceRGBA(r, g, b, 0.14);
            cr.stroke();
            path(pts);
            cr.setLineWidth((isArea ? 2 : 2.2) * k);
            cr.setSourceRGBA(r, g, b, 1);
            cr.stroke();
            const dots = si === 0 ? marks : [pts.length - 1];
            for (const i of dots) {
                const [px, py] = pts[i];
                cr.arc(px, py, 3.6 * k, 0, 2 * Math.PI);
                cr.setSourceRGBA(...(isLight() ? [1, 1, 1] : [0.06, 0.07, 0.09]), 1);
                cr.fillPreserve();
                cr.setLineWidth(2 * k);
                cr.setSourceRGBA(r, g, b, 1);
                cr.stroke();
            }
        });
        // Noktaların altındaki etiketler (ilki hariç; kenarlarda taşmaz).
        if (label) {
            cr.setFontSize(9.5 * k);
            cr.setSourceRGBA(...ink(0.55));
            for (const i of marks.slice(1)) {
                const text = label(i);
                if (!text)
                    continue;
                const ext = cr.textExtents(text);
                const tx = Math.max(0, Math.min(w - ext.width - 1 * k, x(i) - ext.width / 2));
                cr.moveTo(tx, h - 5 * k);
                cr.showText(text);
            }
        }
        if (hover !== null) {
            const hx = x(hover);
            cr.setLineWidth(1 * k);
            cr.setSourceRGBA(...ink(0.35));
            cr.setDash([3 * k, 3 * k], 0);
            cr.moveTo(hx, top);
            cr.lineTo(hx, top + ph);
            cr.stroke();
            cr.setDash([], 0);
            for (const s of series) {
                const v = s.values[hover];
                if (v === undefined)
                    continue;
                const [r, g, b] = hexToRgba(s.color);
                cr.arc(hx, yOf(axisOf(s))(v), 4.8 * k, 0, 2 * Math.PI);
                cr.setSourceRGBA(r, g, b, 1);
                cr.fillPreserve();
                cr.setLineWidth(2 * k);
                cr.setSourceRGBA(...(isLight() ? [1, 1, 1] : [0.06, 0.07, 0.09]), 1);
                cr.stroke();
            }
        }
        cr.$dispose();
    });
    return area;
}

/** Grafik açıklaması: `[{color, text, line?}]` (line: spline için çizgi, yoksa alan için kare). */
export function chartLegend(items) {
    const box = new St.BoxLayout({style_class: 'kota-legend', x_expand: true});
    for (const it of items) {
        const row = new St.BoxLayout({style_class: 'kota-legend-item'});
        row.add_child(new St.Widget({
            style_class: it.line ? 'kota-legend-line' : 'kota-legend-area',
            style: `background-color: ${it.color};`,
            y_align: Clutter.ActorAlign.CENTER,
        }));
        row.add_child(new St.Label({text: it.text, style_class: 'kota-legend-text', y_align: Clutter.ActorAlign.CENTER}));
        box.add_child(row);
    }
    return box;
}
