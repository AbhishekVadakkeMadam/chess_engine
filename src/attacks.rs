// src/attacks.rs

use std::sync::OnceLock;
use crate::types::Color;
use crate::magic;

pub struct NonSlidingAttacks {
    pub knight_attacks: [u64; 64],
    pub king_attacks: [u64; 64],
    pub pawn_attacks: [[u64; 64]; 2], // [Color::White/Black][Square]
}

static NON_SLIDING_ATTACKS: OnceLock<NonSlidingAttacks> = OnceLock::new();

fn init_non_sliding_attacks() -> NonSlidingAttacks {
    let mut knight_attacks = [0u64; 64];
    let mut king_attacks = [0u64; 64];
    let mut pawn_attacks = [[0u64; 64]; 2];

    let knight_offsets: [(i32, i32); 8] = [
        (2, 1), (2, -1), (-2, 1), (-2, -1),
        (1, 2), (1, -2), (-1, 2), (-1, -2),
    ];

    let king_offsets: [(i32, i32); 8] = [
        (1, 0), (-1, 0), (0, 1), (0, -1),
        (1, 1), (1, -1), (-1, 1), (-1, -1),
    ];

    for sq in 0..64 {
        let r = (sq / 8) as i32;
        let f = (sq % 8) as i32;

        // Knight
        let mut k_bb = 0u64;
        for (dr, df) in knight_offsets {
            let nr = r + dr;
            let nf = f + df;
            if nr >= 0 && nr < 8 && nf >= 0 && nf < 8 {
                k_bb |= 1u64 << (nr * 8 + nf);
            }
        }
        knight_attacks[sq] = k_bb;

        // King
        let mut king_bb = 0u64;
        for (dr, df) in king_offsets {
            let nr = r + dr;
            let nf = f + df;
            if nr >= 0 && nr < 8 && nf >= 0 && nf < 8 {
                king_bb |= 1u64 << (nr * 8 + nf);
            }
        }
        king_attacks[sq] = king_bb;

        // White Pawn Attacks
        let mut wp_bb = 0u64;
        if r + 1 < 8 {
            if f - 1 >= 0 { wp_bb |= 1u64 << ((r + 1) * 8 + (f - 1)); }
            if f + 1 < 8 { wp_bb |= 1u64 << ((r + 1) * 8 + (f + 1)); }
        }
        pawn_attacks[Color::White as usize][sq] = wp_bb;

        // Black Pawn Attacks
        let mut bp_bb = 0u64;
        if r - 1 >= 0 {
            if f - 1 >= 0 { bp_bb |= 1u64 << ((r - 1) * 8 + (f - 1)); }
            if f + 1 < 8 { bp_bb |= 1u64 << ((r - 1) * 8 + (f + 1)); }
        }
        pawn_attacks[Color::Black as usize][sq] = bp_bb;
    }

    NonSlidingAttacks {
        knight_attacks,
        king_attacks,
        pawn_attacks,
    }
}

#[inline(always)]
fn get_non_sliding() -> &'static NonSlidingAttacks {
    NON_SLIDING_ATTACKS.get_or_init(init_non_sliding_attacks)
}

#[inline(always)]
pub fn get_knight_attacks(sq: usize) -> u64 {
    get_non_sliding().knight_attacks[sq]
}

#[inline(always)]
pub fn get_king_attacks(sq: usize) -> u64 {
    get_non_sliding().king_attacks[sq]
}

#[inline(always)]
pub fn get_pawn_attacks(sq: usize, color: Color) -> u64 {
    get_non_sliding().pawn_attacks[color as usize][sq]
}

// Re-export sliding attacks from magic.rs
#[inline(always)]
pub fn get_rook_attacks(sq: usize, occ: u64) -> u64 {
    magic::get_rook_attacks(sq, occ)
}

#[inline(always)]
pub fn get_bishop_attacks(sq: usize, occ: u64) -> u64 {
    magic::get_bishop_attacks(sq, occ)
}

#[inline(always)]
pub fn get_queen_attacks(sq: usize, occ: u64) -> u64 {
    magic::get_queen_attacks(sq, occ)
}
