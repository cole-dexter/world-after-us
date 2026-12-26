//! A single-line display alphabet used by the enamel signs, transit plates and marquee.
use super::mesh::{Canvas, Finish::Sign, Tone};
use bevy::{math::vec3, prelude::*};

// Vertex names across a 5 by 5 grid. Slashes lift the pen.
// A B C D E
// F G H I J
// K L M N O
// P Q R S T
// U V W X Y
fn strokes(ch: char) -> &'static str {
    match ch {
        'A' => "UCY/LN",
        'B' => "UADJNK/N TXU",
        'C' => "EDBFPVXY",
        'D' => "UADJTXU",
        'E' => "EAUY/KN",
        'F' => "EAU/KN",
        'G' => "EDBFPVXTO M",
        'H' => "AU/EY/KO",
        'I' => "AE/CW/UY",
        'J' => "AETXV P",
        'K' => "AU/EKY",
        'L' => "AUY",
        'M' => "UAMEY",
        'N' => "UAYE",
        'O' => "BDJTXVPFB",
        'P' => "UADJNK",
        'Q' => "BDJTXVPFB/MY",
        'R' => "UADJNK/MY",
        'S' => "EDBFLOTXVU",
        'T' => "AE/CW",
        'U' => "APVXTE",
        'V' => "AWE",
        'W' => "AUMEY",
        'X' => "AY/EU",
        'Y' => "AME/MW",
        'Z' => "AEUY",
        '0' => "BDJTXVPFB/THF",
        '1' => "FCW/UY",
        '2' => "FBDJM UY",
        '3' => "ADJMTXU",
        '4' => "DPN/OX/DX",
        '5' => "EAKNTXU",
        '6' => "D BFPVXTONK",
        '7' => "AEV",
        '8' => "BDJLPVXTFB/KN",
        '9' => "NKB DJTXV",
        '-' => "KO",
        '+' => "KO/CW",
        _ => "",
    }
}

pub fn lettering(mesh: &mut Canvas, p: Vec3, label: &str, h: f32, tone: Tone) {
    let pitch = h * 0.86;
    let left = p.x - (label.len() as f32 - 1.) * pitch * 0.5;
    for (j, ch) in label.chars().enumerate() {
        let mut last = None;
        for mark in strokes(ch).bytes() {
            if mark == b'/' {
                last = None;
                continue;
            }
            if mark == b' ' {
                continue;
            }
            let i = mark - b'A';
            let a = vec3(
                left + j as f32 * pitch + (f32::from(i % 5) - 2.) * h * 0.15,
                p.y + (2. - f32::from(i / 5)) * h * 0.25,
                p.z,
            );
            if let Some(start) = last {
                let d: Vec3 = a - start;
                let r = d.normalize_or_zero();
                mesh.rect(
                    Sign,
                    (a + start) * 0.5,
                    d + r * h * 0.112,
                    Vec3::Z.cross(r) * h * 0.139,
                    tone,
                );
            }
            last = Some(a);
        }
    }
}
