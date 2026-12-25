// Kota — daraltılıp genişletilebilen bölümler. Başlığa tıklamak bölümü katlar;
// durum `collapsed-sections` ayarında saklanır, oturumlar arasında korunur.

import Clutter from 'gi://Clutter';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {fold} from './anim.js';
import {VERTICAL, label, phIcon} from './widgets.js';

const KEY = 'collapsed-sections';

export function isCollapsed(settings, id) {
    return settings.get_strv(KEY).includes(id);
}

/**
 * Kartın/bölümün başlığını katlama düğmesine çevirir.
 * @param {{head: St.BoxLayout, body: St.Widget, title: St.Label}} sec
 * @param {string} id ayarda saklanan ad
 * @param {Gio.Settings} settings
 * @param {() => void} [onToggle] katlama değişince, canlandırmadan önce çağrılır
 */
export function collapsible(sec, id, settings, onToggle = null) {
    const {head, body, title} = sec;
    const caret = phIcon('caret-right', 12, 'kota-caret');
    caret.set_pivot_point(0.5, 0.5);
    caret.y_align = Clutter.ActorAlign.CENTER;
    const box = new St.BoxLayout({style_class: 'kota-fold-box', x_expand: true});
    const index = head.get_children().indexOf(title);
    head.remove_child(title);
    box.add_child(caret);
    box.add_child(title);
    const button = new St.Button({style_class: 'kota-fold', x_expand: true, can_focus: true, child: box});
    title.bind_property('text', button, 'accessible-name', GObject.BindingFlags.SYNC_CREATE);
    head.insert_child_at_index(button, index);

    const apply = animate => {
        const collapsed = isCollapsed(settings, id);
        const angle = collapsed ? 0 : 90;
        caret.remove_all_transitions();
        if (animate && St.Settings.get().enable_animations)
            caret.ease({rotation_angle_z: angle, duration: 180, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        else
            caret.rotation_angle_z = angle;
        fold(body, collapsed, animate);
    };
    button.connect('clicked', () => {
        const rest = settings.get_strv(KEY).filter(x => x !== id);
        settings.set_strv(KEY, isCollapsed(settings, id) ? rest : [...rest, id]);
        onToggle?.();
        apply(true);
    });
    apply(false);
    return sec;
}

/** Başlığı olmayan içeriği katlanabilir bölüme sarar. */
export function foldable(text, id, settings, content) {
    const actor = new St.BoxLayout({orientation: VERTICAL, x_expand: true});
    const head = new St.BoxLayout({x_expand: true});
    const title = label(text, 'kota-strong-small', {x_expand: true});
    head.add_child(title);
    const body = new St.BoxLayout({orientation: VERTICAL, x_expand: true});
    body.add_child(content);
    actor.add_child(head);
    actor.add_child(body);
    collapsible({head, body, title}, id, settings);
    return actor;
}
