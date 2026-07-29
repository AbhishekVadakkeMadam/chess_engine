// src/zobrist.rs

use std::sync::OnceLock;
use crate::board::{Board, CASTLE_WHITE_KING, CASTLE_WHITE_QUEEN, CASTLE_BLACK_KING, CASTLE_BLACK_QUEEN};
use crate::types::Color;

pub struct ZobristKeys {
    pub pieces: [[u64; 64]; 12],
    pub castling: [u64; 4],
    pub en_passant: [u64; 8],
    pub turn: u64,
}

static ZOBRIST_KEYS: OnceLock<ZobristKeys> = OnceLock::new();

// Polyglot PRNG: seed = seed * 2862933555777941757 + 3037000493
fn init_zobrist_keys() -> ZobristKeys {
    let mut seed = 0u64;
    let mut next_rand = || {
        seed = seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
        seed
    };

    let mut pieces = [[0u64; 64]; 12];
    for p in 0..12 {
        for sq in 0..64 {
            pieces[p][sq] = next_rand();
        }
    }

    let mut castling = [0u64; 4];
    for c in 0..4 {
        castling[c] = next_rand();
    }

    let mut en_passant = [0u64; 8];
    for f in 0..8 {
        en_passant[f] = next_rand();
    }

    let turn = next_rand();

    ZobristKeys {
        pieces,
        castling,
        en_passant,
        turn,
    }
}

#[inline(always)]
pub fn get_zobrist_keys() -> &'static ZobristKeys {
    ZOBRIST_KEYS.get_or_init(init_zobrist_keys)
}

pub fn get_polyglot_hash(board: &Board) -> u64 {
    let keys = get_zobrist_keys();
    let mut hash = 0u64;

    // 1. Pieces
    for sq in 0..64 {
        if let Some((pt, color)) = board.piece_at(sq as u8) {
            let p_idx = (pt as usize) * 2 + (if color == Color::White { 0 } else { 1 });
            hash ^= keys.pieces[p_idx][sq];
        }
    }

    // 2. Castling
    if (board.castling_rights & CASTLE_WHITE_KING) != 0 { hash ^= keys.castling[0]; }
    if (board.castling_rights & CASTLE_WHITE_QUEEN) != 0 { hash ^= keys.castling[1]; }
    if (board.castling_rights & CASTLE_BLACK_KING) != 0 { hash ^= keys.castling[2]; }
    if (board.castling_rights & CASTLE_BLACK_QUEEN) != 0 { hash ^= keys.castling[3]; }

    // 3. En passant file (only if en passant is set)
    if let Some(ep_sq) = board.en_passant {
        let file = ep_sq % 8;
        hash ^= keys.en_passant[file as usize];
    }

    // 4. Turn (Polyglot xors turn key if White is to move)
    if board.side_to_move == Color::White {
        hash ^= keys.turn;
    }

    hash
}
