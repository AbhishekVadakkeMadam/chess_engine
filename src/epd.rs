// src/epd.rs

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use crate::board::Board;
use crate::types::*;
use crate::zobrist::get_polyglot_hash;

#[derive(Debug, Clone)]
pub struct EpdEntry {
    pub fen: String,
    pub best_move_san: Option<String>,
    pub pv_sans: Vec<String>,
    pub comment: Option<String>,
}

pub struct EpdBook {
    pub entries: HashMap<u64, Vec<Move>>,
}

impl EpdBook {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn load_from_file(path: &str) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Failed to open EPD file {}: {}", path, e))?;
        let reader = BufReader::new(file);
        let mut book = EpdBook::new();
        let mut loaded_count = 0usize;

        for line_res in reader.lines() {
            let line = match line_res {
                Ok(l) => l.trim().to_string(),
                Err(_) => continue,
            };

            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if let Some(entry) = parse_epd_line(&line) {
                if let Ok(board) = Board::from_fen(&entry.fen) {
                    let hash = get_polyglot_hash(&board);

                    // Convert SAN best_move or PV moves into engine Move
                    let mut parsed_moves = Vec::new();
                    if let Some(san) = &entry.best_move_san {
                        if let Some(m) = parse_san_or_uci(&board, san) {
                            parsed_moves.push(m);
                        }
                    }
                    for san in &entry.pv_sans {
                        if let Some(m) = parse_san_or_uci(&board, san) {
                            if !parsed_moves.contains(&m) {
                                parsed_moves.push(m);
                            }
                        }
                    }

                    if !parsed_moves.is_empty() {
                        book.entries.entry(hash).or_default().extend(parsed_moves);
                        loaded_count += 1;
                    }
                }
            }
        }

        if loaded_count == 0 {
            return Err("No valid EPD positions parsed".to_string());
        }

        Ok(book)
    }

    pub fn probe(&self, board: &Board) -> Option<Move> {
        let hash = get_polyglot_hash(board);
        let moves = self.entries.get(&hash)?;
        if moves.is_empty() {
            None
        } else {
            Some(moves[0])
        }
    }
}

pub fn parse_epd_line(line: &str) -> Option<EpdEntry> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 4 {
        return None;
    }

    // Standard FEN position (first 4 fields)
    let fen = format!("{} {} {} {}", tokens[0], tokens[1], tokens[2], tokens[3]);

    let rest = if tokens.len() > 4 {
        tokens[4..].join(" ")
    } else {
        String::new()
    };

    let mut best_move_san = None;
    let mut pv_sans = Vec::new();
    let mut comment = None;

    // Operations separated by ';'
    let operations: Vec<&str> = rest.split(';').collect();
    for op in operations {
        let op_str = op.trim();
        if op_str.is_empty() {
            continue;
        }

        let parts: Vec<&str> = op_str.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "bm" => {
                if parts.len() > 1 {
                    best_move_san = Some(parts[1].to_string());
                }
            }
            "pv" => {
                for &m in &parts[1..] {
                    pv_sans.push(m.to_string());
                }
            }
            "c0" => {
                comment = Some(parts[1..].join(" ").trim_matches('"').to_string());
            }
            _ => {
                // If operation starts with a move directly (e.g. e4;)
                if best_move_san.is_none() && !parts[0].contains(' ') {
                    best_move_san = Some(parts[0].to_string());
                }
            }
        }
    }

    Some(EpdEntry {
        fen,
        best_move_san,
        pv_sans,
        comment,
    })
}

pub fn parse_san_or_uci(board: &Board, move_str: &str) -> Option<Move> {
    let legal_moves = board.generate_legal_moves();
    if legal_moves.is_empty() {
        return None;
    }

    // 1. Check if string is direct UCI notation (e.g., e2e4, g1f3, e7e8q)
    for m in &legal_moves {
        if m.uci() == move_str {
            return Some(*m);
        }
    }

    // 2. Clean up SAN string: remove +, #, !, ?, =, etc.
    let clean = move_str.trim_matches(|c| c == '+' || c == '#' || c == '!' || c == '?');

    // 3. Handle Castling notation
    if clean == "O-O" || clean == "0-0" {
        return legal_moves.into_iter().find(|m| m.is_castle && (m.to % 8 == 6));
    }
    if clean == "O-O-O" || clean == "0-0-0" {
        return legal_moves.into_iter().find(|m| m.is_castle && (m.to % 8 == 2));
    }

    // 4. Parse Piece Type & Promotion
    let (clean_san, promo_type) = if let Some(idx) = clean.find('=') {
        let san_part = &clean[..idx];
        let promo_part = &clean[idx + 1..];
        let p = match promo_part.chars().next()? {
            'Q' | 'q' => PieceType::Queen,
            'R' | 'r' => PieceType::Rook,
            'B' | 'b' => PieceType::Bishop,
            'N' | 'n' => PieceType::Knight,
            _ => return None,
        };
        (san_part, Some(p))
    } else {
        (clean, None)
    };

    let first_char = clean_san.chars().next()?;
    let (target_piece, body) = match first_char {
        'N' => (PieceType::Knight, &clean_san[1..]),
        'B' => (PieceType::Bishop, &clean_san[1..]),
        'R' => (PieceType::Rook, &clean_san[1..]),
        'Q' => (PieceType::Queen, &clean_san[1..]),
        'K' => (PieceType::King, &clean_san[1..]),
        _ => (PieceType::Pawn, clean_san), // Pawn move
    };

    // Body contains target square at the end (e.g. 'e4', 'xd5', 'f3', 'ad1')
    let body_clean = body.replace('x', "");
    if body_clean.len() < 2 {
        return None;
    }

    let target_str = &body_clean[body_clean.len() - 2..];
    let to_sq = string_to_square(target_str)?;
    let disambig = &body_clean[..body_clean.len() - 2];

    for m in legal_moves {
        if m.to != to_sq || m.piece != target_piece {
            continue;
        }

        if let Some(p) = promo_type {
            if m.promotion != Some(p) {
                continue;
            }
        }

        // Check disambiguation (file or rank matching)
        if !disambig.is_empty() {
            let mut match_ok = true;
            for ch in disambig.chars() {
                if ch >= 'a' && ch <= 'h' {
                    let file = (ch as u8) - b'a';
                    if (m.from % 8) != file {
                        match_ok = false;
                        break;
                    }
                } else if ch >= '1' && ch <= '8' {
                    let rank = (ch as u8) - b'1';
                    if (m.from / 8) != rank {
                        match_ok = false;
                        break;
                    }
                }
            }
            if !match_ok {
                continue;
            }
        }

        return Some(m);
    }

    None
}
