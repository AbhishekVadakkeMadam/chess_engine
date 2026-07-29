// src/board.rs

use crate::movegen::is_square_attacked;
use crate::types::*;

pub const CASTLE_WHITE_KING: u8 = 1 << 0;
pub const CASTLE_WHITE_QUEEN: u8 = 1 << 1;
pub const CASTLE_BLACK_KING: u8 = 1 << 2;
pub const CASTLE_BLACK_QUEEN: u8 = 1 << 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    pub pieces: [u64; 6],        // Pawn, Knight, Bishop, Rook, Queen, King
    pub colors: [u64; 2],        // White, Black
    pub side_to_move: Color,
    pub castling_rights: u8,
    pub en_passant: Option<u8>,
    pub halfmove: u16,
    pub fullmove: u16,
}

impl Board {
    pub fn empty() -> Self {
        Self {
            pieces: [0; 6],
            colors: [0; 2],
            side_to_move: Color::White,
            castling_rights: 0,
            en_passant: None,
            halfmove: 0,
            fullmove: 1,
        }
    }

    pub fn startpos() -> Self {
        Self::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()
    }

    #[inline(always)]
    pub fn occupancy(&self) -> u64 {
        self.colors[Color::White as usize] | self.colors[Color::Black as usize]
    }

    #[inline(always)]
    pub fn color_occupancy(&self, color: Color) -> u64 {
        self.colors[color as usize]
    }

    #[inline(always)]
    pub fn piece_occupancy(&self, piece: PieceType) -> u64 {
        self.pieces[piece as usize]
    }

    #[inline(always)]
    pub fn piece_color_occupancy(&self, piece: PieceType, color: Color) -> u64 {
        self.pieces[piece as usize] & self.colors[color as usize]
    }

    pub fn put_piece(&mut self, sq: u8, piece: PieceType, color: Color) {
        set_bit(&mut self.pieces[piece as usize], sq);
        set_bit(&mut self.colors[color as usize], sq);
    }

    pub fn remove_piece(&mut self, sq: u8) -> Option<(PieceType, Color)> {
        let mask = 1u64 << sq;
        let color = if (self.colors[Color::White as usize] & mask) != 0 {
            Color::White
        } else if (self.colors[Color::Black as usize] & mask) != 0 {
            Color::Black
        } else {
            return None;
        };

        clear_bit(&mut self.colors[color as usize], sq);

        for &pt in PieceType::ALL.iter() {
            if (self.pieces[pt as usize] & mask) != 0 {
                clear_bit(&mut self.pieces[pt as usize], sq);
                return Some((pt, color));
            }
        }
        None
    }

    pub fn piece_at(&self, sq: u8) -> Option<(PieceType, Color)> {
        let mask = 1u64 << sq;
        let color = if (self.colors[Color::White as usize] & mask) != 0 {
            Color::White
        } else if (self.colors[Color::Black as usize] & mask) != 0 {
            Color::Black
        } else {
            return None;
        };

        for &pt in PieceType::ALL.iter() {
            if (self.pieces[pt as usize] & mask) != 0 {
                return Some((pt, color));
            }
        }
        None
    }

    pub fn is_in_check(&self, color: Color) -> bool {
        let king_bb = self.piece_color_occupancy(PieceType::King, color);
        if king_bb == 0 {
            return false;
        }
        let king_sq = king_bb.trailing_zeros() as u8;
        is_square_attacked(self, king_sq, color.opposite())
    }

    pub fn make_move(&self, m: &Move) -> Board {
        let mut next = self.clone();
        let us = self.side_to_move;
        let them = us.opposite();

        next.en_passant = None;
        next.halfmove += 1;

        if us == Color::Black {
            next.fullmove += 1;
        }

        // 1. Remove moving piece from 'from' square
        next.remove_piece(m.from);

        // 2. Handle captures
        if m.is_capture {
            next.halfmove = 0;
            if m.is_en_passant {
                let ep_captured_sq = match us {
                    Color::White => m.to - 8,
                    Color::Black => m.to + 8,
                };
                next.remove_piece(ep_captured_sq);
            } else {
                next.remove_piece(m.to);
            }
        }

        // 3. Reset halfmove on pawn moves
        if m.piece == PieceType::Pawn {
            next.halfmove = 0;
        }

        // 4. Handle double push
        if m.is_double_push {
            let ep_sq = match us {
                Color::White => m.from + 8,
                Color::Black => m.from - 8,
            };
            next.en_passant = Some(ep_sq);
        }

        // 5. Place moving or promoted piece on 'to' square
        let placed_piece = m.promotion.unwrap_or(m.piece);
        next.put_piece(m.to, placed_piece, us);

        // 6. Handle castling Rook movement
        if m.is_castle {
            match m.to {
                6 => { // White O-O (e1g1) -> Rook h1(7) -> f1(5)
                    next.remove_piece(7);
                    next.put_piece(5, PieceType::Rook, Color::White);
                }
                2 => { // White O-O-O (e1c1) -> Rook a1(0) -> d1(3)
                    next.remove_piece(0);
                    next.put_piece(3, PieceType::Rook, Color::White);
                }
                62 => { // Black O-O (e8g8) -> Rook h8(63) -> f8(61)
                    next.remove_piece(63);
                    next.put_piece(61, PieceType::Rook, Color::Black);
                }
                58 => { // Black O-O-O (e8c8) -> Rook a8(56) -> d8(59)
                    next.remove_piece(56);
                    next.put_piece(59, PieceType::Rook, Color::Black);
                }
                _ => {}
            }
        }

        // 7. Update Castling Rights
        if m.piece == PieceType::King {
            match us {
                Color::White => next.castling_rights &= !(CASTLE_WHITE_KING | CASTLE_WHITE_QUEEN),
                Color::Black => next.castling_rights &= !(CASTLE_BLACK_KING | CASTLE_BLACK_QUEEN),
            }
        }

        if m.from == 0 || m.to == 0 { next.castling_rights &= !CASTLE_WHITE_QUEEN; }
        if m.from == 7 || m.to == 7 { next.castling_rights &= !CASTLE_WHITE_KING; }
        if m.from == 56 || m.to == 56 { next.castling_rights &= !CASTLE_BLACK_QUEEN; }
        if m.from == 63 || m.to == 63 { next.castling_rights &= !CASTLE_BLACK_KING; }

        next.side_to_move = them;
        next
    }

    pub fn generate_legal_moves(&self) -> Vec<Move> {
        let pseudo_moves = crate::movegen::generate_moves(self);
        let us = self.side_to_move;
        let mut legal_moves = Vec::with_capacity(pseudo_moves.len());

        for m in pseudo_moves {
            if m.is_castle {
                if self.is_in_check(us) {
                    continue;
                }
                let passed_sq = match m.to {
                    6 => 5,   // F1
                    2 => 3,   // D1
                    62 => 61, // F8
                    58 => 59, // D8
                    _ => continue,
                };
                if is_square_attacked(self, passed_sq, us.opposite()) {
                    continue;
                }
            }

            let next_board = self.make_move(&m);
            if !next_board.is_in_check(us) {
                legal_moves.push(m);
            }
        }

        legal_moves
    }

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let mut board = Board::empty();
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.is_empty() {
            return Err("Empty FEN string".to_string());
        }

        let ranks: Vec<&str> = parts[0].split('/').collect();
        if ranks.len() != 8 {
            return Err("Invalid FEN: must have 8 ranks".to_string());
        }

        for (rank_idx, rank_str) in ranks.iter().enumerate() {
            let rank = (7 - rank_idx) as u8;
            let mut file = 0u8;

            for ch in rank_str.chars() {
                if ch.is_ascii_digit() {
                    let count = ch.to_digit(10).unwrap() as u8;
                    file += count;
                } else {
                    if file >= 8 {
                        return Err(format!("Invalid FEN: rank {} too long", rank + 1));
                    }
                    let sq = rank * 8 + file;
                    let (pt, color) = match ch {
                        'P' => (PieceType::Pawn, Color::White),
                        'N' => (PieceType::Knight, Color::White),
                        'B' => (PieceType::Bishop, Color::White),
                        'R' => (PieceType::Rook, Color::White),
                        'Q' => (PieceType::Queen, Color::White),
                        'K' => (PieceType::King, Color::White),
                        'p' => (PieceType::Pawn, Color::Black),
                        'n' => (PieceType::Knight, Color::Black),
                        'b' => (PieceType::Bishop, Color::Black),
                        'r' => (PieceType::Rook, Color::Black),
                        'q' => (PieceType::Queen, Color::Black),
                        'k' => (PieceType::King, Color::Black),
                        _ => return Err(format!("Invalid FEN char: {}", ch)),
                    };
                    board.put_piece(sq, pt, color);
                    file += 1;
                }
            }
        }

        if parts.len() > 1 {
            board.side_to_move = match parts[1] {
                "w" => Color::White,
                "b" => Color::Black,
                _ => return Err(format!("Invalid side to move: {}", parts[1])),
            };
        }

        if parts.len() > 2 {
            let castling = parts[2];
            if castling != "-" {
                for ch in castling.chars() {
                    match ch {
                        'K' => board.castling_rights |= CASTLE_WHITE_KING,
                        'Q' => board.castling_rights |= CASTLE_WHITE_QUEEN,
                        'k' => board.castling_rights |= CASTLE_BLACK_KING,
                        'q' => board.castling_rights |= CASTLE_BLACK_QUEEN,
                        _ => {}
                    }
                }
            }
        }

        if parts.len() > 3 && parts[3] != "-" {
            board.en_passant = string_to_square(parts[3]);
        }

        if parts.len() > 4 {
            board.halfmove = parts[4].parse().unwrap_or(0);
        }

        if parts.len() > 5 {
            board.fullmove = parts[5].parse().unwrap_or(1);
        }

        Ok(board)
    }
}
