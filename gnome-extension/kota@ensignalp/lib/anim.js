// Kota — yumuşak geçişler: değer değişince halka/çizgi eski konumundan yenisine
// kayar, bölümler yumuşakça daralıp genişler. GNOME'da animasyonlar kapalıysa
// (erişilebilirlik) doğrudan son hâl gösterilir.

import Clutter from 'gi://Clutter';
import St from 'gi://St';

const VALUE_MS = 600;
const FOLD_MS = 180;

/** Anahtar → en son çizilen oran; yeniden kurulan gösterge kaldığı yerden başlar. */
const lastShown = new Map();

function enabled() {
    return St.Settings.get().enable_animations;
}

/**
 * Çizim alanının oranını yönetir. Dönüş: o an çizilecek oranı veren işlev.
 * @param {St.DrawingArea} area
 * @param {string|null} key göstergenin kimliği (null: animasyonsuz)
 * @param {number} target 0–1
 */
export function animatedFraction(area, key, target) {
    if (key === null)
        return () => target;
    const from = lastShown.get(key) ?? target;
    let shown = from;
    let timeline = null;
    const finish = () => {
        shown = target;
        lastShown.set(key, target);
    };
    if (Math.abs(from - target) < 0.001 || !enabled()) {
        finish();
        return () => shown;
    }
    const start = () => {
        if (!area.mapped || timeline)
            return;
        timeline = new Clutter.Timeline({actor: area, duration: VALUE_MS});
        timeline.connect('new-frame', tl => {
            shown = from + (target - from) * (1 - (1 - tl.get_progress()) ** 3);
            lastShown.set(key, shown);
            area.queue_repaint();
        });
        timeline.connect('completed', () => {
            finish();
            area.queue_repaint();
        });
        timeline.start();
    };
    area.connect('notify::mapped', start);
    area.connect('destroy', () => timeline?.stop());
    start();
    return () => shown;
}

/** Bölüm gövdesini açar/kapatır. */
export function fold(body, collapsed, animate = true) {
    body.remove_all_transitions();
    body.set_height(-1);
    if (!animate || !enabled() || !body.get_parent()?.mapped) {
        body.opacity = 255;
        body.visible = !collapsed;
        return;
    }
    body.clip_to_allocation = true;
    const done = () => {
        body.set_height(-1);
        body.opacity = 255;
        body.clip_to_allocation = false;
        body.visible = !collapsed;
    };
    body.visible = true;
    const width = body.width > 0 ? body.width : body.get_parent().width;
    const [, natural] = body.get_preferred_height(width);
    body.height = collapsed ? natural : 0;
    body.opacity = collapsed ? 255 : 0;
    body.ease({
        height: collapsed ? 0 : natural,
        opacity: collapsed ? 0 : 255,
        duration: FOLD_MS,
        mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        onStopped: isFinished => {
            if (isFinished)
                done();
        },
    });
}

export function clearAnim() {
    lastShown.clear();
}
