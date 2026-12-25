// Kota — açılır pencere zemini: Blur My Shell uyumu ve düz renge dönüş.
//
// Blur My Shell (BMS) açılır pencereleri `popup-menu-content` hedefinden
// bulanıklaştırır ve kendi köşe yarıçapını uygular. Yarı saydam zemin yalnızca
// arkasında gerçekten bulanıklık varken okunur: BMS güç tasarrufunda durur,
// bu yüzden o durumda GNOME'un varsayılan menü rengi opak olarak kullanılır.

import Gio from 'gi://Gio';
import St from 'gi://St';

const BMS_UUID = 'blur-my-shell@aunetx';
const BMS_SCHEMA = 'org.gnome.shell.extensions.blur-my-shell';
const ENABLED = 1; // ExtensionState.ACTIVE

/** GNOME Shell 51 menü renkleri; tema okunamazsa kullanılır. */
const FALLBACK = {
    dark: {background: 'rgb(54, 54, 58)', border: 'rgb(66, 66, 71)'},
    light: {background: 'rgb(250, 250, 251)', border: 'rgb(230, 230, 235)'},
};

const rgb = c => `rgb(${c.red}, ${c.green}, ${c.blue})`;

/**
 * GNOME temasının menü rengi, her zaman opak: `{background, border}`.
 * Eşleşmeyen bir öğeden okunur (eklentilerin `uiGroup` altındaki kuralları
 * karışmasın). Tema istenen açık/koyu tonda değilse sabit renkler döner.
 * @param {boolean|null} light istenen ton; null: temanın yazı rengine göre
 */
export function solidMenuColors(light = null) {
    const luma = c => (c.red * 299 + c.green * 587 + c.blue * 114) / 1000;
    const probe = new St.Widget({style_class: 'popup-menu-content', visible: false});
    global.stage.add_child(probe);
    try {
        const node = probe.get_theme_node();
        const bg = node.get_background_color();
        light ??= luma(node.get_foreground_color()) < 128;
        const fallback = light ? FALLBACK.light : FALLBACK.dark;
        if (bg.alpha === 0 || luma(bg) > 127 !== light)
            return fallback;
        const border = node.get_border_color(St.Side.TOP);
        return {background: rgb(bg), border: border.alpha === 255 ? rgb(border) : fallback.border};
    } finally {
        probe.destroy();
    }
}

export class BlurWatcher {
    /**
     * @param {object} extensionManager Main.extensionManager
     * @param {() => void} onChange
     */
    constructor(extensionManager, onChange) {
        this._manager = extensionManager;
        this._onChange = onChange;
        this._root = null;
        this._settings = null;
        this._stateId = extensionManager.connect('extension-state-changed', (_m, ext) => {
            if (ext?.uuid === BMS_UUID) {
                this._load();
                this._onChange();
            }
        });
        this._power = Gio.PowerProfileMonitor.dup_default();
        this._power.connectObject('notify::power-saver-enabled', () => this._onChange(), this);
        this._load();
    }

    _unload() {
        this._root?.disconnectObject(this);
        this._settings?.disconnectObject(this);
        this._root = null;
        this._settings = null;
    }

    _load() {
        this._unload();
        const ext = this._manager.lookup(BMS_UUID);
        if (!ext || ext.state !== ENABLED)
            return;
        try {
            const dir = ext.dir.get_child('schemas');
            const src = Gio.SettingsSchemaSource.new_from_directory(dir.get_path(),
                Gio.SettingsSchemaSource.get_default(), false);
            const open = id => {
                const schema = src.lookup(id, true);
                if (!schema)
                    return null;
                const s = new Gio.Settings({settings_schema: schema});
                s.connectObject('changed', () => this._onChange(), this);
                return s;
            };
            this._root = open(BMS_SCHEMA);
            this._settings = open(`${BMS_SCHEMA}.popup`);
        } catch (e) {
            console.warn(`Kota: Blur My Shell settings unavailable: ${e.message}`);
            this._unload();
        }
    }

    /** Güç tasarrufu profili açık mı. */
    get powerSaver() {
        return this._power?.power_saver_enabled ?? false;
    }

    /** {active, radius} — active: menülerin arkasında şu an bulanıklık var mı. */
    get state() {
        const s = this._settings;
        if (!s)
            return {active: false, radius: null};
        const has = (o, k) => Boolean(o?.settings_schema.has_key(k));
        const on = k => !has(s, k) || s.get_boolean(k);
        // BMS'in `power-saver` ayarı açıksa (varsayılan) güç tasarrufunda bulanıklık durur.
        const paused = this.powerSaver && has(this._root, 'power-saver') && this._root.get_boolean('power-saver');
        const active = has(s, 'blur') && s.get_boolean('blur') && on('blur-menus') && !paused;
        const radius = has(s, 'menu-corner-radius') ? s.get_int('menu-corner-radius')
            : has(s, 'corner-radius') ? s.get_int('corner-radius') : null;
        return {active, radius};
    }

    destroy() {
        this._unload();
        this._power?.disconnectObject(this);
        this._power = null;
        if (this._stateId)
            this._manager.disconnect(this._stateId);
        this._stateId = 0;
        this._onChange = () => {};
    }
}
