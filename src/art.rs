//! Ilustraciones propias en SVG. Sustituyen a las fotos hasta que se carguen desde el panel.

use maud::{Html, html};

/// Isotipo PROVISIONAL, dibujado a partir de la descripción (copa + T + S + gotas).
/// Se reemplaza por el logo original cuando se reciba.
pub fn mark() -> Html {
    html! {
        svg.mark viewBox="0 0 64 64" aria-hidden="true" focusable="false" {
            g fill="none" stroke="currentColor" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" {
                path d="M13 13H51" {}
                path d="M14 13C14 34 21 41 32 41S50 34 50 13" {}
                path d="M32 41V58M21 58H43" {}
                path d="M39 21C36 17.500 26 18 26 23C26 28 38 26.500 38 32C38 36.500 28 36.500 25 33" {}
            }
            g fill="currentColor" {
                circle cx="57" cy="7" r="2.6" {} circle cx="50" cy="4" r="1.7" {} circle cx="61" cy="15" r="1.6" {}
            }
        }
    }
}

fn orange(cx: i32, cy: i32, r: i32, turn: i32) -> Html {
    html! {
        g transform=(format!("translate({cx} {cy}) rotate({turn}) scale({})", f64::from(r) / 50.0)) {
            circle r="50" fill="#f5842a" {}
            circle r="43" fill="#ffe9c9" {}
            @for i in 0..8 {
                path transform=(format!("rotate({})", i * 45)) d="M0 -6L13 -34Q0 -44 -13 -34Z" fill="#ff9b3d" {}
            }
        }
    }
}

fn berry(cx: i32, cy: i32, r: i32) -> Html {
    html! {
        circle cx=(cx) cy=(cy) r=(r) fill="#2f0716" {}
        circle cx=(cx - r / 3) cy=(cy - r / 3) r=(r / 4) fill="#a9476a" {}
    }
}

/// Copa grande de la portada y del cierre. El borde superior queda en y=30 de 600 y
/// el labio derecho en x=370 de 400: el CSS usa esas proporciones para alinear el vertido.
pub fn glass(id: &str, spill: bool) -> Html {
    let clip = format!("{id}-taza");
    html! {
        svg.glass viewBox="0 0 400 600" aria-hidden="true" focusable="false" {
            defs { clipPath id=(clip) { path d="M34 34C34 250 100 330 200 330S366 250 366 34Z" {} } }
            g clip-path=(format!("url(#{clip})")) {
                path d="M34 34H366V340H34Z" fill="#ffffff" fill-opacity=".07" {}
                g.fill {
                    path d="M-40 62C30 44 80 78 150 62S290 44 440 62V400H-40Z" fill="#b5173f" {}
                    path d="M-40 84C40 104 90 70 170 86S320 104 440 82V400H-40Z" fill="#8c1034" {}
                    (orange(128, 118, 50, 12))
                    (orange(262, 150, 58, -20))
                    (orange(186, 232, 44, 30))
                    (berry(212, 92, 15)) (berry(92, 196, 14)) (berry(258, 246, 13)) (berry(150, 292, 11))
                }
                path d="M62 70C66 190 98 256 128 286" stroke="#fff" stroke-opacity=".38" stroke-width="11" stroke-linecap="round" fill="none" {}
            }
            g fill="none" stroke="#fff" stroke-width="13" stroke-linecap="round" stroke-linejoin="round" {
                path d="M30 30C30 254 98 334 200 334S370 254 370 30" {}
                path d="M200 334V586M104 588H296" {}
            }
            // Lo que se desborda por el labio; de ahí sale el hilo de la portada.
            @if spill { path.spill d="M268 72C300 26 370 -34 370 40" fill="none" vector-effect="non-scaling-stroke" {} }
        }
    }
}

struct Tone {
    light: &'static str,
    deep: &'static str,
    label: &'static str,
}

fn bottle(t: &Tone) -> Html {
    html! {
        svg.art viewBox="0 0 220 460" aria-hidden="true" focusable="false" {
            ellipse cx="110" cy="444" rx="84" ry="11" fill="#2a0a14" fill-opacity=".14" {}
            rect x="83" y="8" width="54" height="40" rx="9" fill="#d9a066" {}
            path d="M86 40H134V108C134 146 184 150 184 206V410Q184 442 152 442H68Q36 442 36 410V206C36 150 86 146 86 108Z" fill=(t.light) {}
            path d="M36 226C70 212 96 240 128 226S170 214 184 224V410Q184 442 152 442H68Q36 442 36 410Z" fill=(t.deep) {}
            (orange(76, 398, 27, 8)) (orange(142, 392, 31, -18)) (berry(110, 420, 11)) (berry(60, 236, 10)) (berry(158, 238, 11))
            rect x="36" y="258" width="148" height="100" fill="#fff" {}
            g transform="translate(78 274) scale(1)" fill="none" stroke=(t.label) stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round" {
                path d="M13 13H51" {}
                path d="M14 13C14 34 21 41 32 41S50 34 50 13" {}
                path d="M32 41V58M21 58H43" {}
                path d="M39 21C36 17.500 26 18 26 23C26 28 38 26.500 38 32C38 36.500 28 36.500 25 33" {}
            }
            path d="M98 56V112C98 152 52 160 52 206V244" stroke="#fff" stroke-opacity=".5" stroke-width="8" stroke-linecap="round" fill="none" {}
        }
    }
}

fn cheese(x: i32, y: i32, scale: f64, body: &str, rind: &str) -> Html {
    html! {
        g transform=(format!("translate({x} {y}) scale({scale})")) {
            path d="M0 40L78 6Q96 14 96 34V60H0Z" fill=(rind) {}
            path d="M0 40H96V66H0Z" fill=(body) {}
            circle cx="24" cy="53" r="5" fill=(rind) {} circle cx="58" cy="50" r="7" fill=(rind) {} circle cx="80" cy="58" r="4" fill=(rind) {}
        }
    }
}

fn board(big: bool) -> Html {
    html! {
        svg.art viewBox="0 0 420 260" aria-hidden="true" focusable="false" {
            ellipse cx="205" cy="236" rx="180" ry="12" fill="#2a0a14" fill-opacity=".14" {}
            rect x="14" y="166" width="352" height="56" rx="28" fill="#a8602f" {}
            rect x="14" y="156" width="352" height="54" rx="27" fill="#cf8748" {}
            rect x="352" y="172" width="58" height="22" rx="11" fill="#cf8748" {}
            (cheese(52, 100, 1.05, "#ffd467", "#f2b233"))
            (cheese(172, 112, 0.84, "#fff3d6", "#f3d9a2"))
            g { (berry(276, 164, 14)) (berry(300, 166, 14)) (berry(288, 144, 14)) (berry(312, 146, 13)) (berry(300, 126, 13)) }
            path d="M300 114C304 98 316 96 324 90" stroke="#5f7a2c" stroke-width="5" stroke-linecap="round" fill="none" {}
            @if big {
                (orange(150, 94, 28, 10))
                (cheese(212, 66, 0.72, "#ffb469", "#f0893c"))
                (berry(70, 90, 11)) (berry(92, 82, 11))
            }
        }
    }
}

fn gift(big: bool) -> Html {
    html! {
        svg.art viewBox="0 0 420 300" aria-hidden="true" focusable="false" {
            ellipse cx="210" cy="280" rx="170" ry="12" fill="#2a0a14" fill-opacity=".14" {}
            g transform="translate(118 2) rotate(-7) scale(.5)" {
                rect x="83" y="8" width="54" height="40" rx="9" fill="#d9a066" {}
                path d="M86 40H134V108C134 146 184 150 184 206V410H36V206C36 150 86 146 86 108Z" fill="#8c1034" {}
                path d="M98 56V112C98 152 52 160 52 206V300" stroke="#fff" stroke-opacity=".45" stroke-width="9" stroke-linecap="round" fill="none" {}
            }
            @if big { (cheese(232, 74, 1.0, "#ffd467", "#f2b233")) (berry(330, 128, 13)) (berry(346, 118, 12)) }
            @else { (orange(268, 122, 34, 14)) (berry(316, 126, 13)) }
            rect x="66" y="134" width="288" height="146" rx="12" fill="#d92b52" {}
            rect x="52" y="118" width="316" height="40" rx="10" fill="#f0506f" {}
            rect x="186" y="118" width="46" height="162" fill="#ffe9c9" {}
            path d="M209 138C170 92 128 116 152 138S209 138 209 138S290 160 266 138S248 92 209 138Z" fill="#fff" {}
            g transform="translate(262 186) rotate(6)" {
                rect width="76" height="50" rx="5" fill="#fff" {}
                path d="M12 17H64M12 31H46" stroke="#d92b52" stroke-width="5" stroke-linecap="round" {}
            }
        }
    }
}

pub fn product(key: &str) -> Html {
    match key {
        "botella-blanca" => bottle(&Tone { light: "#f7e2a0", deep: "#e7bf56", label: "#8a6212" }),
        "botella-rosada" => bottle(&Tone { light: "#f9b3bd", deep: "#ea6d83", label: "#c23457" }),
        "tabla" => board(false),
        "tabla-grande" => board(true),
        "caja" => gift(false),
        "caja-grande" => gift(true),
        _ => bottle(&Tone { light: "#b5173f", deep: "#7a0c2c", label: "#7a0c2c" }),
    }
}
