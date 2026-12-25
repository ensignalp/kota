// Kota — canlı metinler. Süreye bağlı etiketler ("2 sa 47 dk") kendilerini
// saniyede bir yeniler; pencere yeniden çizilmez. Zamanlayıcı yalnızca ekranda
// canlı bir etiket varken çalışır, menüler kapalıyken hiç uyanmaz.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

const mapped = new Map();
let timerId = 0;

function run(refresh) {
    try {
        refresh();
    } catch (e) {
        console.warn(`Kota: live label: ${e.message}`);
    }
}

function startTimer() {
    if (timerId)
        return;
    timerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => {
        for (const refresh of [...mapped.values()])
            run(refresh);
        if (mapped.size)
            return GLib.SOURCE_CONTINUE;
        timerId = 0;
        return GLib.SOURCE_REMOVE;
    });
}

/** `actor` ekrandayken `refresh` saniyede bir (ve her görünüşünde) çağrılır. */
export function keepLive(actor, refresh) {
    const sync = () => {
        if (actor.mapped) {
            mapped.set(actor, refresh);
            run(refresh);
            startTimer();
        } else {
            mapped.delete(actor);
        }
    };
    actor.connect('notify::mapped', sync);
    actor.connect('destroy', () => mapped.delete(actor));
    if (actor.mapped)
        sync();
    return actor;
}

/** Metni `text()` ile üretilen etiket; yalnızca metin değişince dokunulur. */
export function liveLabel(text, styleClass = '', props = {}) {
    const l = new St.Label({text: String(text() ?? ''), style_class: styleClass,
        y_align: Clutter.ActorAlign.CENTER, ...props});
    return keepLive(l, () => {
        const t = String(text() ?? '');
        if (l.text !== t)
            l.text = t;
    });
}

/** Eklenti kapanırken: zamanlayıcı ve başvurular kalmasın. */
export function stopLive() {
    if (timerId)
        GLib.source_remove(timerId);
    timerId = 0;
    mapped.clear();
}
