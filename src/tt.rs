// src/tt.rs

use crate::types::*;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

pub const TT_EXACT: u8 = 0;
pub const TT_LOWERBOUND: u8 = 1; // Beta cutoff
pub const TT_UPPERBOUND: u8 = 2; // Alpha fail-low

#[derive(Clone, Copy, Debug)]
pub struct TTEntry {
    pub key: u64,
    pub depth: u8,
    pub flag: u8,
    pub score: i16,
    pub best_move: Move,
    pub age: u8,
}

pub struct TranspositionTable {
    entries: Vec<AtomicTTEntry>,
    size_mask: usize,
    pub current_age: AtomicU8,
}

// Atomic container for thread-safe lock-free TT access
struct AtomicTTEntry {
    word0: AtomicU64, // key ^ data
    word1: AtomicU64, // depth | flag | score | move | age
}

impl TranspositionTable {
    pub fn new(size_mb: usize) -> Self {
        let entry_count = (size_mb * 1024 * 1024) / std::mem::size_of::<AtomicTTEntry>();
        let num_entries = entry_count.next_power_of_two() / 2;
        let size_mask = num_entries - 1;

        let mut entries = Vec::with_capacity(num_entries);
        for _ in 0..num_entries {
            entries.push(AtomicTTEntry {
                word0: AtomicU64::new(0),
                word1: AtomicU64::new(0),
            });
        }

        Self {
            entries,
            size_mask,
            current_age: AtomicU8::new(0),
        }
    }

    pub fn new_search(&self) {
        self.current_age.fetch_add(1, Ordering::Relaxed);
    }

    pub fn probe(&self, key: u64) -> Option<TTEntry> {
        let index = (key as usize) & self.size_mask;
        let entry = &self.entries[index];

        let w0 = entry.word0.load(Ordering::Relaxed);
        let w1 = entry.word1.load(Ordering::Relaxed);

        if w0 == 0 && w1 == 0 {
            return None;
        }

        let stored_key = w0 ^ w1;
        if stored_key != key {
            return None;
        }

        let depth = (w1 & 0xFF) as u8;
        let flag = ((w1 >> 8) & 0xFF) as u8;
        let score = ((w1 >> 16) & 0xFFFF) as i16;
        let from = ((w1 >> 32) & 0x3F) as u8;
        let to = ((w1 >> 38) & 0x3F) as u8;
        let piece_code = ((w1 >> 44) & 0x7) as u8;
        let promo_code = ((w1 >> 47) & 0x7) as u8;
        let is_capture = ((w1 >> 50) & 0x1) != 0;
        let age = ((w1 >> 51) & 0xFF) as u8;

        let piece = match piece_code {
            0 => PieceType::Pawn,
            1 => PieceType::Knight,
            2 => PieceType::Bishop,
            3 => PieceType::Rook,
            4 => PieceType::Queen,
            _ => PieceType::King,
        };

        let promotion = match promo_code {
            1 => Some(PieceType::Knight),
            2 => Some(PieceType::Bishop),
            3 => Some(PieceType::Rook),
            4 => Some(PieceType::Queen),
            _ => None,
        };

        let best_move = Move {
            from,
            to,
            piece,
            promotion,
            is_capture,
            is_en_passant: false,
            is_castle: false,
            is_double_push: false,
        };

        Some(TTEntry {
            key,
            depth,
            flag,
            score,
            best_move,
            age,
        })
    }

    pub fn store(&self, key: u64, depth: u8, flag: u8, score: i16, best_move: Move) {
        let index = (key as usize) & self.size_mask;
        let entry = &self.entries[index];
        let age = self.current_age.load(Ordering::Relaxed);

        // Replacement strategy: Overwrite if older generation or deeper search
        let existing_w1 = entry.word1.load(Ordering::Relaxed);
        let existing_depth = (existing_w1 & 0xFF) as u8;
        let existing_age = ((existing_w1 >> 51) & 0xFF) as u8;

        if existing_age == age && existing_depth > depth {
            return;
        }

        let p_code = match best_move.piece {
            PieceType::Pawn => 0u64,
            PieceType::Knight => 1u64,
            PieceType::Bishop => 2u64,
            PieceType::Rook => 3u64,
            PieceType::Queen => 4u64,
            PieceType::King => 5u64,
        };

        let promo_code = match best_move.promotion {
            Some(PieceType::Knight) => 1u64,
            Some(PieceType::Bishop) => 2u64,
            Some(PieceType::Rook) => 3u64,
            Some(PieceType::Queen) => 4u64,
            _ => 0u64,
        };

        let cap_flag = if best_move.is_capture { 1u64 } else { 0u64 };

        let w1 = (depth as u64)
            | ((flag as u64) << 8)
            | (((score as u16) as u64) << 16)
            | ((best_move.from as u64) << 32)
            | ((best_move.to as u64) << 38)
            | (p_code << 44)
            | (promo_code << 47)
            | (cap_flag << 50)
            | ((age as u64) << 51);

        let w0 = key ^ w1;

        entry.word0.store(w0, Ordering::Relaxed);
        entry.word1.store(w1, Ordering::Relaxed);
    }
}

