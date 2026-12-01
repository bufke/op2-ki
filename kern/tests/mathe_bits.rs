//! Bitgenauigkeit der Mathefunktionen, die Entscheidungen beeinflussen (op2-ki#17, gemeldet von Bufke, GitHub #1):
//! tanh/sin/cos/atan2 laufen ueber die Rust-Crate libm statt ueber die C-Mathebibliothek des Systems; dieselben
//! Eingaben muessen auf Linux, Windows (DLL) und macOS dieselben Bits liefern. Die Pruefsumme ist auf Linux
//! (x86_64) und als i686-pc-windows-msvc unter Wine gemessen.
//! Bit-exactness of decision-relevant math (tanh/sin/cos/atan2 via libm, not the system C library).

fn fnv(h: &mut u64, bits: u64) { for i in 0..8 { *h ^= (bits >> (8 * i)) & 0xff; *h = h.wrapping_mul(0x100000001b3); } }

fn pruefsumme(sys: bool) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut z = 0x9e3779b97f4a7c15u64;
    let mut zufall = || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; (z >> 11) as f64 / (1u64 << 53) as f64 };
    for _ in 0..200_000 {
        let (a, b) = ((zufall() - 0.5) * 24.0, (zufall() - 0.5) * 400.0);
        if sys {
            // nur zum Vergleich: die Systembibliothek (darf je Plattform abweichen)
            // for comparison only: the system library (may differ per platform)
            fnv(&mut h, (a as f32).tanh().to_bits() as u64);
            fnv(&mut h, b.sin().to_bits());
            fnv(&mut h, b.cos().to_bits());
            fnv(&mut h, a.atan2(b).to_bits());
        } else {
            fnv(&mut h, libm::tanhf(a as f32).to_bits() as u64);
            fnv(&mut h, libm::sin(b).to_bits());
            fnv(&mut h, libm::cos(b).to_bits());
            fnv(&mut h, libm::atan2(a, b).to_bits());
        }
    }
    h
}

#[test]
fn libm_bitgleich() {
    let h = pruefsumme(false);
    println!("pruefsumme libm {h:#018x}, System {:#018x}", pruefsumme(true));
    assert_eq!(h, ERWARTET, "libm liefert andere Bits als auf der Referenzplattform");
}

const ERWARTET: u64 = 0x6196990313cfff95;
