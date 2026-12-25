// Kota — ilerleme çizgileri: yuvarlak iz, degrade dolgu ve tempo işareti.
//
// Tempo işareti, pencerenin geçen süresine göre "eşit hızla kullansaydın
// şu an nerede olurdun" noktasını gösterir: dolgu işareti geçtiyse
// beklenenden hızlı tüketiyorsun demektir.

import Cairo from 'cairo';
import St from 'gi://St';

import {animatedFraction} from './anim.js';
import {parseTime} from './i18n.js';
import {hexToRgba, ink} from './widgets.js';

/** Pencerenin geçen süre oranı (0–1); bilinmiyorsa `null`. */
export function paceOf(w, nowMs = Date.now()) {
    const reset = parseTime(w?.resets_at);
    const secs = w?.window_seconds;
    if (Number.isNaN(reset) || !secs)
        return null;
    const start = reset - secs * 1000;
    return Math.max(0, Math.min(1, (nowMs - start) / (secs * 1000)));
}

function darken(hex, amount) {
    const [r, g, b] = hexToRgba(hex);
    const mix = c => Math.round(c * (1 - amount) * 255).toString(16).padStart(2, '0');
    return `#${mix(r)}${mix(g)}${mix(b)}`;
}

function lighten(hex, amount) {
    const [r, g, b] = hexToRgba(hex);
    const mix = c => Math.round((c + (1 - c) * amount) * 255).toString(16).padStart(2, '0');
    return `#${mix(r)}${mix(g)}${mix(b)}`;
}

/** Tam yuvarlatılmış dikdörtgen (kısa kenarın yarısı kadar yarıçap). */
function roundedBar(cr, x, y, w, h) {
    const r = Math.min(h, w) / 2;
    cr.newSubPath();
    cr.arc(x + w - r, y + r, r, -Math.PI / 2, 0);
    cr.arc(x + w - r, y + h - r, r, 0, Math.PI / 2);
    cr.arc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
    cr.arc(x + r, y + r, r, Math.PI, Math.PI * 1.5);
    cr.closePath();
}

/**
 * Yuvarlak uçlu ilerleme çizgisi (Cairo ile çizilir).
 * - İz: koyu, ince; kalın çizgilerde %25/%50/%75 hizasında silik çentikler.
 * - Dolgu: koyudan açığa degrade, üstte ince parlaklık; uçta yumuşak hale ve
 *   küçük bir topuz (yalnız kalın çizgilerde).
 * - Tempo: izin üstünden altına uzanan ince bir iğne ve tepesinde küçük üçgen.
 * @param {object} o
 * @param {number} o.fraction 0–1 (1'i aşan değerler kırpılır)
 * @param {string} o.color dolgu rengi (#rrggbb)
 * @param {number|null} [o.pace] tempo işareti konumu (0–1)
 * @param {number} [o.height] çizgi kalınlığı (px)
 * @param {string|null} [o.key] gösterge kimliği: değer değişince yumuşakça kayar
 * @param {number[]} [o.track] iz rengi [r, g, b, a] (0–1)
 */
export function progressLine({fraction, color, pace = null, height = 6, track = null, key = null}) {
    track ??= ink(0.08);
    const rich = height >= 6;
    const pad = pace !== null ? 5 : rich ? 3 : 1;
    const area = new St.DrawingArea({
        style_class: 'kota-progress',
        x_expand: true,
        height: height + pad * 2,
    });
    const shown = animatedFraction(area, key, Math.max(0, Math.min(1, fraction ?? 0)));
    const [r, g, b] = hexToRgba(color);
    const [dr, dg, db] = hexToRgba(darken(color, 0.28));
    const [lr, lg, lb] = hexToRgba(lighten(color, 0.3));
    area.connect('repaint', a => {
        const f = shown();
        const cr = a.get_context();
        const [w, hh] = a.get_surface_size();
        const k = hh / (height + pad * 2);
        const h = height * k;
        const y = (hh - h) / 2;
        const inset = rich ? h * 0.9 : 0; // topuz ve hale taşmasın
        const tw = w - inset * 2;
        // İz
        roundedBar(cr, inset, y, tw, h);
        cr.setSourceRGBA(...track);
        cr.fill();
        if (rich) {
            cr.setLineWidth(1 * k);
            cr.setSourceRGBA(...ink(0.1));
            for (const q of [0.25, 0.5, 0.75]) {
                const qx = Math.round(inset + tw * q) + 0.5;
                cr.moveTo(qx, y + h * 0.25);
                cr.lineTo(qx, y + h * 0.75);
                cr.stroke();
            }
        }
        if (f > 0) {
            const fw = Math.max(h, tw * f);
            const ex = inset + fw;
            if (rich) {
                // Uçta yumuşak hale
                const glow = new Cairo.RadialGradient(ex - h / 2, y + h / 2, 0, ex - h / 2, y + h / 2, h * 2.2);
                glow.addColorStopRGBA(0, r, g, b, 0.45);
                glow.addColorStopRGBA(1, r, g, b, 0);
                cr.setSource(glow);
                cr.arc(ex - h / 2, y + h / 2, h * 2.2, 0, 2 * Math.PI);
                cr.fill();
            }
            // Koyudan açığa degrade dolgu
            const grad = new Cairo.LinearGradient(inset, 0, ex, 0);
            grad.addColorStopRGBA(0, dr, dg, db, 1);
            grad.addColorStopRGBA(1, lr, lg, lb, 1);
            roundedBar(cr, inset, y, fw, h);
            cr.setSource(grad);
            cr.fillPreserve();
            // Üst parlaklık
            const gloss = new Cairo.LinearGradient(0, y, 0, y + h);
            gloss.addColorStopRGBA(0, 1, 1, 1, 0.22);
            gloss.addColorStopRGBA(0.5, 1, 1, 1, 0);
            cr.setSource(gloss);
            cr.fill();
            if (rich) {
                // Uç topuzu
                cr.arc(ex - h / 2, y + h / 2, h * 0.78, 0, 2 * Math.PI);
                cr.setSourceRGBA(lr, lg, lb, 1);
                cr.fill();
                cr.arc(ex - h / 2, y + h / 2, h * 0.34, 0, 2 * Math.PI);
                cr.setSourceRGBA(1, 1, 1, 0.9);
                cr.fill();
            }
        }
        if (pace !== null) {
            // İnce tempo iğnesi + üçgen başlık
            const px = Math.round(inset + tw * pace) + 0.5;
            cr.setLineWidth(1.5 * k);
            cr.setSourceRGBA(...ink(0.85));
            cr.moveTo(px, 3 * k);
            cr.lineTo(px, hh - 1 * k);
            cr.stroke();
            cr.moveTo(px - 3.5 * k, 0);
            cr.lineTo(px + 3.5 * k, 0);
            cr.lineTo(px, 4 * k);
            cr.closePath();
            cr.fill();
        }
        cr.$dispose();
    });
    return area;
}

/** Tempoya göre fark (yüzde puanı): pozitifse beklenenden hızlı. */
export function paceDelta(w, nowMs = Date.now()) {
    const p = paceOf(w, nowMs);
    if (p === null || w.estimated)
        return null;
    return w.used_percent - p * 100;
}
