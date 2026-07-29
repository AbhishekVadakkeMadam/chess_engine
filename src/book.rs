// src/book.rs

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use crate::board::Board;
use crate::epd::EpdBook;
use crate::types::*;
use crate::zobrist::get_polyglot_hash;

pub fn probe_book(board: &Board, book_path: &str) -> Option<Move> {
    if book_path.to_ascii_lowercase().ends_with(".epd") {
        if let Ok(epd_book) = EpdBook::load_from_file(book_path) {
            return epd_book.probe(board);
        }
        return None;
    }

    probe_polyglot_bin(board, book_path)
}

pub fn probe_polyglot_bin(board: &Board, book_path: &str) -> Option<Move> {
    let mut file = File::open(book_path).ok()?;
    let file_len = file.metadata().ok()?.len();
    let num_entries = (file_len / 16) as usize;
    if num_entries == 0 {
        return None;
    }

    let target_key = get_polyglot_hash(board);

    // Binary search over 16-byte Polyglot entries
    let mut low = 0usize;
    let mut high = num_entries - 1;
    let mut found_index = None;

    while low <= high {
        let mid = (low + high) / 2;
        file.seek(SeekFrom::Start((mid * 16) as u64)).ok()?;

        let mut buf = [0u8; 8];
        file.read_exact(&mut buf).ok()?;
        let entry_key = u64::from_be_bytes(buf);

        if entry_key == target_key {
            found_index = Some(mid);
            break;
        } else if entry_key < target_key {
            low = mid + 1;
        } else {
            if mid == 0 {
                break;
            }
            high = mid - 1;
        }
    }

    let mid = found_index?;

    // Find first entry with target_key
    let mut first = mid;
    while first > 0 {
        file.seek(SeekFrom::Start(((first - 1) * 16) as u64)).ok()?;
        let mut buf = [0u8; 8];
        file.read_exact(&mut buf).ok()?;
        let k = u64::from_be_bytes(buf);
        if k == target_key {
            first -= 1;
        } else {
            break;
        }
    }

    // Collect all candidate moves for target_key
    let mut candidate_moves = Vec::new();
    let mut curr = first;

    loop {
        file.seek(SeekFrom::Start((curr * 16) as u64)).ok()?;
        let mut entry_buf = [0u8; 16];
        if file.read_exact(&mut entry_buf).is_err() {
            break;
        }

        let key = u64::from_be_bytes([
            entry_buf[0], entry_buf[1], entry_buf[2], entry_buf[3],
            entry_buf[4], entry_buf[5], entry_buf[6], entry_buf[7],
        ]);

        if key != target_key {
            break;
        }

        let move_u16 = u16::from_be_bytes([entry_buf[8], entry_buf[9]]);
        let weight = u16::from_be_bytes([entry_buf[10], entry_buf[11]]);

        candidate_moves.push((move_u16, weight));
        curr += 1;
    }

    if candidate_moves.is_empty() {
        return None;
    }

    // Select candidate with highest weight
    candidate_moves.sort_by(|a, b| b.1.cmp(&a.1));
    let (best_move_u16, _) = candidate_moves[0];

    // Decode Polyglot u16 move into engine Move
    let from_file = ((best_move_u16 >> 6) & 7) as u8;
    let from_rank = ((best_move_u16 >> 9) & 7) as u8;
    let to_file = (best_move_u16 & 7) as u8;
    let to_rank = ((best_move_u16 >> 3) & 7) as u8;
    let promo = ((best_move_u16 >> 12) & 7) as u8;

    let from_sq = from_rank * 8 + from_file;
    let mut to_sq = to_rank * 8 + to_file;

    let promotion_piece = match promo {
        1 => Some(PieceType::Knight),
        2 => Some(PieceType::Bishop),
        3 => Some(PieceType::Rook),
        4 => Some(PieceType::Queen),
        _ => None,
    };

    let (piece_type, _) = board.piece_at(from_sq)?;

    let mut is_castle = false;
    if piece_type == PieceType::King {
        if from_sq == 4 && to_sq == 7 { to_sq = 6; is_castle = true; }       // White O-O
        else if from_sq == 4 && to_sq == 0 { to_sq = 2; is_castle = true; }  // White O-O-O
        else if from_sq == 60 && to_sq == 63 { to_sq = 62; is_castle = true; } // Black O-O
        else if from_sq == 60 && to_sq == 56 { to_sq = 58; is_castle = true; } // Black O-O-O
    }

    let mut m = Move::new(from_sq, to_sq, piece_type);
    m.promotion = promotion_piece;
    m.is_castle = is_castle;
    m.is_capture = board.piece_at(to_sq).is_some();

    Some(m)
}
