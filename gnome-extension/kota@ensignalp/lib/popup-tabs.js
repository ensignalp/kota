// Kota — sekmeli açılır pencere (Görünüm → Düzen → Sekmeler): üstte sağlayıcı
// sekmeleri; seçili sağlayıcının başlığı, limit pencereleri, bakiye/ayrıntılar,
// maliyet ve token özeti; ardından etkinlik grafiği, canlı ajanlar ve menü
// öğeleri. Bölümler ince ayırıcılarla ayrılır. Grafik, ajan ağacı ve alt
// bilgi kart düzeninden (KotaPopup) miras alınır.

import Clutter from 'gi://Clutter';
import St from 'gi://St';

import {collapsible} from './collapse.js';
import {liveLabel} from './live.js';
import {headline} from './panel.js';
import {KotaPopup, dim, hasIncident, needsAction, visibleData} from './popup.js';
import {statsBlock, windowTiles} from './stats.js';
import {paceOf, progressLine} from './progress.js';
import {paceText} from './summary.js';
import {VERTICAL, ink, label, phGicon, phIcon, providerIcon, ringColor} from './widgets.js';

/** Sekme satırı başına en fazla sağlayıcı. */
const TABS_PER_ROW = 6;

function capitalize(t) {
    return t ? t[0].toLocaleUpperCase() + t.slice(1) : t;
}

function separator() {
    return new St.Widget({style_class: 'kota-sep', x_expand: true});
}

/** Başlıklı düz bölüm. Dönüş: {card, body, right, head, title} (kart ile aynı biçim). */
function section(title, rightText = '') {
    const c = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-section', x_expand: true});
    const head = new St.BoxLayout({style_class: 'kota-section-head', x_expand: true});
    const titleLabel = label(title, 'kota-section-title', {x_expand: true});
    head.add_child(titleLabel);
    const right = label(rightText, 'kota-section-right');
    head.add_child(right);
    c.add_child(head);
    const body = new St.BoxLayout({orientation: VERTICAL, x_expand: true, style_class: 'kota-section-body'});
    c.add_child(body);
    return {card: c, body, right, head, title: titleLabel};
}

/** Metin ya da saniyede bir yenilenen metin işlevi. */
function textLabel(text, cls, props = {}) {
    return (typeof text === 'function' ? liveLabel : label)(text, cls, props);
}

/** Sol ve sağ metinli satır ("%2 kullanıldı ······ 3 sa sonra yenilenir"). */
function splitRow(left, right, leftClass = 'kota-row-text', rightClass = 'kota-row-dim') {
    const row = new St.BoxLayout({x_expand: true, style_class: 'kota-split'});
    row.add_child(textLabel(left, leftClass, {x_expand: true}));
    if (right)
        row.add_child(textLabel(right, rightClass));
    return row;
}

export class KotaTabsPopup extends KotaPopup {
    _build() {
        const s = this._strings;
        this.actor.add_style_class_name('kota-tabs-layout');
        this.actor.style = `width: ${this._settings.get_int('popup-width')}px;`;

        this._tabs = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-tabs', x_expand: true});
        this.actor.add_child(this._tabs);
        this.actor.add_child(separator());

        // Seçili sağlayıcının bölümleri.
        this._provider = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-provider', x_expand: true});
        this.actor.add_child(this._provider);

        this._activitySep = separator();
        this.actor.add_child(this._activitySep);
        this._activity = section(s.t('card_activity'));
        // Aralık seçici: 24 sa · 7 gün · 30 gün
        this._range = new St.BoxLayout({style_class: 'kota-range', y_align: Clutter.ActorAlign.CENTER});
        this._rangeBtns = {};
        for (const [id, key] of [['24h', 'range_24h'], ['7d', 'range_7d'], ['30d', 'range_30d']]) {
            const b = new St.Button({style_class: 'kota-range-btn', label: s.t(key), toggle_mode: true, can_focus: true});
            b.connect('clicked', () => {
                this._settings.set_string('activity-range', id);
                this._renderActivity();
            });
            this._rangeBtns[id] = b;
            this._range.add_child(b);
        }
        this._activity.head.insert_child_at_index(this._range, 1);
        collapsible(this._activity, 'activity', this._settings, () => this._renderActivity());
        this.actor.add_child(this._activity.card);

        this._liveSep = separator();
        this.actor.add_child(this._liveSep);
        this._live = collapsible(section(s.t('card_live')), 'live', this._settings);
        this._liveScroll = new St.ScrollView({
            style_class: 'kota-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true,
            x_expand: true,
        });
        this._liveList = new St.BoxLayout({orientation: VERTICAL, x_expand: true, style_class: 'kota-live-list'});
        this._liveScroll.set_child(this._liveList);
        this._live.body.add_child(this._liveScroll);
        this._entry = new St.Entry({
            style_class: 'kota-filter',
            hint_text: s.t('filter_hint'),
            can_focus: true,
            x_expand: true,
            primary_icon: phIcon('magnifying-glass', 14),
            text: this._filter,
        });
        this._entry.clutter_text.connect('text-changed', () => {
            this._filter = this._entry.get_text().trim().toLowerCase();
            this._renderLive();
        });
        this._live.body.add_child(this._entry);
        this.actor.add_child(this._live.card);

        // Menü öğeleri
        this.actor.add_child(separator());
        const actions = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-menu-items', x_expand: true});
        this._connectItem = this._menuItem('key', s.t('menu_connect'),
            () => this._selected && this._actions.connect(this._selected));
        actions.add_child(this._connectItem);
        this._statusItem = this._menuItem('warning', s.t('service_open'), () => {
            const p = this._selectedProvider();
            if (p?.service?.url)
                this._actions.openUrl(p.service.url);
        });
        actions.add_child(this._statusItem);
        actions.add_child(this._menuItem('arrow-clockwise', s.t('refresh_now'), () => this._actions.refresh()));
        this._pauseItem = this._menuItem('pause', s.t('pause'), () => this._actions.togglePause());
        actions.add_child(this._pauseItem);
        this.actor.add_child(actions);

        this.actor.add_child(separator());
        const bottom = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-menu-items', x_expand: true});
        bottom.add_child(this._menuItem('gear', s.t('menu_settings'), () => this._actions.openSettings()));
        this.actor.add_child(bottom);

        this._footer = dim('', 'kota-footer');
        this.actor.add_child(this._footer);
        this._applyVisibility();
    }

    /** Menü satırı: isteğe bağlı simge + metin; üzerine gelince vurgulanır. */
    _menuItem(iconName, text, onClick) {
        const box = new St.BoxLayout({x_expand: true, style_class: 'kota-menu-item-box'});
        let icon = null;
        if (iconName) {
            icon = phIcon(iconName, 16, 'kota-menu-item-icon');
            box.add_child(icon);
        }
        const l = label(text, 'kota-menu-item-label', {x_expand: true});
        box.add_child(l);
        const b = new St.Button({style_class: 'kota-menu-item', x_expand: true, can_focus: true, child: box});
        b.connect('clicked', onClick);
        b._label = l;
        b._icon = icon;
        return b;
    }

    _applyVisibility() {
        const st = this._settings;
        const activity = st.get_boolean('show-activity');
        const agents = st.get_boolean('show-agents');
        this._activity.card.visible = this._activitySep.visible = activity;
        this._live.card.visible = this._liveSep.visible = agents;
        this._entry.visible = st.get_boolean('show-filter') && agents;
    }

    update(snapshot, error) {
        this._snapshot = snapshot;
        this._error = error;
        this._strings.setFx(snapshot?.fx);
        const s = this._strings;
        const paused = Boolean(snapshot?.paused);
        this._pauseItem._icon.gicon = phGicon(paused ? 'play' : 'pause');
        this._pauseItem._label.text = paused ? s.t('resume') : s.t('pause');
        this._pickSelected();
        const providers = snapshot?.providers?.map(p => visibleData(p, p.id === this._selected));
        this._draw('tabs', [providers?.map(p => ({...p, local: null})), this._selected, this._shared()], () => this._renderTabs());
        this._draw('provider', [providers?.find(p => p.id === this._selected), this._selected, paused, this._shared(),
            snapshot?.activity?.daily, snapshot?.activity?.daily_cost], () => this._renderProvider());
        this._drawActivity();
        this._drawLive();
        this._renderFooter();
    }

    _selectedProvider() {
        return this._snapshot?.providers?.find(x => x.id === this._selected) ?? null;
    }

    /** Seçim geçersizse ilk bağlı sağlayıcıyı (yoksa ilkini) seç. */
    _pickSelected() {
        const providers = this._snapshot?.providers ?? [];
        if (providers.some(p => p.id === this._selected))
            return;
        this._selected = (providers.find(p => p.status === 'ok') ?? providers[0])?.id ?? null;
    }

    _select(id) {
        if (this._selected === id)
            return;
        this._selected = id;
        this._renderTabs();
        this._renderProvider();
    }

    // ---------------------------------------------------------------- sekmeler

    _tab(p) {
        const selected = p.id === this._selected;
        const w = headline(p);
        const btn = new St.Button({style_class: 'kota-tab', x_expand: true, can_focus: true, accessible_name: p.name});
        if (selected)
            btn.add_style_class_name('selected');
        const col = new St.BoxLayout({orientation: VERTICAL, x_expand: true, style_class: 'kota-tab-box'});
        const icon = providerIcon(this._extPath, p.id, {size: 18, name: p.name, colored: !selected,
            styleClass: 'kota-tab-icon'});
        icon.x_align = Clutter.ActorAlign.CENTER;
        col.add_child(icon);
        const name = hasIncident(p) ? `${p.name} ⚠` : p.name;
        col.add_child(label(name, 'kota-tab-name', {x_align: Clutter.ActorAlign.CENTER}));
        let frac = 0;
        if (w)
            frac = w.used_percent / 100;
        else if (p.balance?.kind === 'spend' && p.balance.budget)
            frac = p.balance.amount / p.balance.budget;
        col.add_child(progressLine({
            fraction: frac,
            color: w ? ringColor(p.id, w, p.stale) : '#8b949e',
            height: 3,
            key: `tab|${p.id}`,
            track: selected ? [1, 1, 1, 0.3] : ink(0.12),
        }));
        btn.set_child(col);
        btn.connect('clicked', () => this._select(p.id));
        return btn;
    }

    _renderTabs() {
        this._tabs.destroy_all_children();
        const providers = this._snapshot?.providers ?? [];
        this._tabs.visible = providers.length > 0;
        if (!providers.length)
            return;
        const rows = Math.ceil(providers.length / TABS_PER_ROW);
        const perRow = Math.ceil(providers.length / rows);
        let row = null;
        providers.forEach((p, i) => {
            if (i % perRow === 0) {
                row = new St.BoxLayout({x_expand: true, style_class: 'kota-tab-row'});
                this._tabs.add_child(row);
            }
            row.add_child(this._tab(p));
        });
        const rest = providers.length % perRow;
        if (row && rest)
            for (let k = rest; k < perRow; k++)
                row.add_child(new St.Widget({x_expand: true, style_class: 'kota-tab kota-empty'}));
    }

    // ---------------------------------------------------------------- sağlayıcı

    _renderProvider() {
        const s = this._strings;
        const box = this._provider;
        box.destroy_all_children();
        const p = this._selectedProvider();
        this._connectItem.visible = Boolean(p && needsAction(p));
        if (p)
            this._connectItem._label.text = `${s.connectLabel(p)}…`;
        const svc = p ? s.serviceLabel(p.service) : null;
        this._statusItem.visible = Boolean(svc);
        if (svc)
            this._statusItem._label.text = `${s.t('service_open')} — ${svc}`;

        if (!this._snapshot || !p) {
            const sec = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-section', x_expand: true});
            if (!this._snapshot && this._error?.kind === 'service-missing') {
                sec.add_child(label(s.t('service_missing'), 'kota-section-title'));
                sec.add_child(dim(s.t('service_missing_hint')));
            } else if (!this._snapshot && this._error) {
                sec.add_child(label(s.t('service_error'), 'kota-section-title'));
                sec.add_child(dim(this._error.message));
            } else {
                sec.add_child(dim(this._snapshot ? s.t('no_providers') : s.t('loading')));
            }
            box.add_child(sec);
            return;
        }

        box.add_child(this._header(p));
        const windows = p.windows ?? [];
        const tiles = this._settings.get_string('window-style') === 'tiles'
            ? windowTiles(p, s, {remaining: this._settings.get_boolean('show-remaining'),
                showPace: this._settings.get_boolean('show-pace')})
            : null;
        if (tiles) {
            box.add_child(separator());
            const sec = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-section', x_expand: true});
            sec.add_child(tiles);
            box.add_child(sec);
        } else if (windows.length) {
            box.add_child(separator());
            const sec = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-section kota-windows', x_expand: true});
            for (const w of windows)
                sec.add_child(this._window(p, w));
            box.add_child(sec);
        }
        for (const part of [this._extra(p), this._tokens(p)]) {
            if (part) {
                box.add_child(separator());
                box.add_child(part);
            }
        }
    }

    /** Ad (büyük), "Güncellendi: az önce" ve plan; durum, kesinti ve uyarılar. */
    _header(p) {
        const s = this._strings;
        const sec = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-section kota-head', x_expand: true});
        const top = new St.BoxLayout({x_expand: true, style_class: 'kota-head-top'});
        top.add_child(label(p.name, 'kota-head-name', {x_expand: true}));
        if (this._snapshot?.paused)
            top.add_child(label(s.t('paused'), 'kota-subtitle kota-paused'));
        sec.add_child(top);
        let status;
        if (p.status === 'ok') {
            status = () => {
                const at = this._snapshot?.providers?.find(x => x.id === p.id)?.fetched_at ?? this._snapshot?.generated_at;
                return s.fmt('updated_ago', {when: s.ago(at)});
            };
        } else {
            status = capitalize(s.status(p));
        }
        sec.add_child(splitRow(status, p.plan ?? '', `kota-row-dim ${p.status === 'ok' ? '' : `kota-status-${p.status}`}`));
        const accounts = this._accountRow(p);
        if (accounts)
            sec.add_child(accounts);
        const svc = s.serviceLabel(p.service);
        if (svc)
            sec.add_child(dim(`⚠ ${s.t('service_head')}: ${svc} — ${p.service.description}`,
                hasIncident(p) ? 'kota-warn-text' : ''));
        if (p.stale && p.fetched_at) {
            const src = p.source === 'local_logs' ? `${s.t('local_log')} · ` : '';
            sec.add_child(dim(src + s.staleSince(p.fetched_at), 'kota-warn-text'));
        }
        if ((p.status === 'error' || p.status === 'unsupported') && p.message)
            sec.add_child(dim(p.message));
        return sec;
    }

    /** Pencere: başlık, ilerleme çizgisi, "%2 kullanıldı · 3 sa sonra yenilenir", tempo, 30 gün. */
    _window(p, w) {
        const s = this._strings;
        const box = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-window', x_expand: true});
        box.add_child(label(s.windowLabel(w), 'kota-window-title'));
        const showPace = this._settings.get_boolean('show-pace') && !p.stale;
        box.add_child(progressLine({
            fraction: w.used_percent / 100,
            color: ringColor(p.id, w, p.stale),
            pace: showPace ? paceOf(w) : null,
            height: 6,
            key: `line|${p.id}|${w.id}`,
        }));
        const remaining = this._settings.get_boolean('show-remaining');
        const shown = remaining ? Math.max(0, 100 - w.used_percent) : w.used_percent;
        const left = `${s.percent(shown, w.estimated)} ${remaining ? s.t('left') : s.t('used')}`;
        const sev = p.stale || w.estimated ? '' : ` kota-sev-${w.severity}`;
        const right = p.stale && p.fetched_at ? s.asOf(p.fetched_at) : w.resets_at ? () => capitalize(s.resetsIn(w.resets_at)) : '';
        box.add_child(splitRow(left, right, `kota-row-text${sev}`));
        if (w.exhausts_at && !p.stale) {
            box.add_child(dim(s.exhausts(w.exhausts_at), 'kota-warn-text'));
        } else if (showPace) {
            const t = paceText(s, w);
            if (t)
                box.add_child(dim(t));
        }
        return box;
    }

    /** Bakiye/harcama ve sağlayıcı ayrıntıları ("Ek kullanım", kredi…). */
    _extra(p) {
        const s = this._strings;
        const details = (p.details ?? []).filter(d => !d.id.startsWith('weekly_share:'));
        if (!p.balance && !details.length)
            return null;
        const sec = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-section', x_expand: true});
        if (p.balance) {
            const b = p.balance;
            const box = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-window', x_expand: true});
            box.add_child(label(b.kind === 'spend' ? s.t('spend') : s.t('balance'), 'kota-window-title'));
            if (b.budget) {
                const frac = b.amount / b.budget;
                box.add_child(progressLine({fraction: frac, color: ringColor(p.id, {used_percent: frac * 100}, false), height: 6}));
                box.add_child(splitRow(`${s.money(b.amount, b.currency)} / ${s.money(b.budget, b.currency)}`,
                    `${s.percent(frac * 100)} ${s.t('used')}`));
            } else {
                box.add_child(label(s.money(b.amount, b.currency), 'kota-balance-value'));
            }
            sec.add_child(box);
        }
        const rest = details;
        if (rest.length) {
            const box = new St.BoxLayout({orientation: VERTICAL, style_class: 'kota-window', x_expand: true});
            if (!p.balance)
                box.add_child(label(s.t('card_extra'), 'kota-window-title'));
            for (const d of rest)
                box.add_child(splitRow(s.detailLabel(d), s.detailValue(d.value)));
            sec.add_child(box);
        }
        return sec;
    }

    /** Yerel loglardan: maliyet, hız, bugün/oturum token'ı, modeller, son 30 gün. */
    _tokens(p) {
        const s = this._strings;
        const act = this._snapshot?.activity;
        const month = (act?.daily ?? []).slice(-30).reduce((a, b) => a + b, 0);
        const monthCost = (act?.daily_cost ?? []).slice(-30).reduce((a, b) => a + b, 0);
        const stats = statsBlock(p, s, this._settings.get_string('accent-color'),
            {shares: this._settings.get_string('window-style') !== 'tiles'});
        if (!stats && !month)
            return null;
        const sec = collapsible(section(s.t('card_tokens')), 'stats', this._settings);
        if (p.local?.cost_today !== null && p.local?.cost_today !== undefined)
            sec.right.text = s.usd(p.local.cost_today);
        if (stats)
            sec.body.add_child(stats);
        if (month) {
            let t = s.fmt('tokens_30d', {n: s.tokens(month)});
            if (monthCost > 0)
                t += ` · ${s.usd(monthCost)}`;
            sec.body.add_child(label(t, 'kota-row-text'));
            if (monthCost > 0 && act?.unpriced_tokens)
                sec.body.add_child(dim(s.fmt('cost_unpriced', {n: s.tokens(act.unpriced_tokens)})));
        }
        return sec.card;
    }
}
