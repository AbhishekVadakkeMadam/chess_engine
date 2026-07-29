// src/san.rs

use crate::board::Board;
use crate::types::*;

/// Formats a move into Standard Algebraic Notation (SAN) based on the board state *before* the move.
pub fn to_san(board: &Board, m: &Move) -> String {
    // 1. Castling
    if m.is_castle {
        let file_to = m.to % 8;
        if file_to == 6 {
            let mut san = "O-O".to_string();
            append_check_or_mate(board, m, &mut san);
            return san;
        } else if file_to == 2 {
            let mut san = "O-O-O".to_string();
            append_check_or_mate(board, m, &mut san);
            return san;
        }
    }

    let mut san = String::new();

    // 2. Pawn moves
    if m.piece == PieceType::Pawn {
        if m.is_capture {
            let from_file = ((m.from % 8) + b'a') as char;
            san.push(from_file);
            san.push('x');
        }
        san.push_str(&square_to_string(m.to));
        if let Some(promo) = m.promotion {
            san.push('=');
            san.push(match promo {
                PieceType::Queen => 'Q',
                PieceType::Rook => 'R',
                PieceType::Bishop => 'B',
                PieceType::Knight => 'N',
                _ => 'Q',
            });
        }
        append_check_or_mate(board, m, &mut san);
        return san;
    }

    // 3. Piece moves (N, B, R, Q, K)
    let piece_char = match m.piece {
        PieceType::Knight => 'N',
        PieceType::Bishop => 'B',
        PieceType::Rook => 'R',
        PieceType::Queen => 'Q',
        PieceType::King => 'K',
        PieceType::Pawn => ' ',
    };
    san.push(piece_char);

    // Disambiguation check
    let legal_moves = board.generate_legal_moves();
    let ambiguous_candidates: Vec<&Move> = legal_moves
        .iter()
        .filter(|candidate| {
            candidate.piece == m.piece
                && candidate.to == m.to
                && candidate.from != m.from
        })
        .collect();

    if !ambiguous_candidates.is_empty() {
        let from_file = m.from % 8;
        let from_rank = m.from / 8;

        let same_file = ambiguous_candidates
            .iter()
            .any(|cand| (cand.from % 8) == from_file);
        let same_rank = ambiguous_candidates
            .iter()
            .any(|cand| (cand.from / 8) == from_rank);

        if !same_file {
            san.push((from_file + b'a') as char);
        } else if !same_rank {
            san.push((from_rank + b'1') as char);
        } else {
            san.push((from_file + b'a') as char);
            san.push((from_rank + b'1') as char);
        }
    }

    if m.is_capture {
        san.push('x');
    }

    san.push_str(&square_to_string(m.to));

    append_check_or_mate(board, m, &mut san);

    san
}

fn append_check_or_mate(board: &Board, m: &Move, san: &mut String) {
    let next_board = board.make_move(m);
    if next_board.is_in_check(next_board.side_to_move) {
        let next_legal = next_board.generate_legal_moves();
        if next_legal.is_empty() {
            san.push('#');
        } else {
            san.push('+');
        }
    }
}

/// Converts a line of moves starting from a board into a vector of SAN move strings.
pub fn format_pv_san(board: &Board, pv: &[Move]) -> String {
    let mut san_list = Vec::new();
    let mut curr_board = board.clone();
    for m in pv {
        let san = to_san(&curr_board, m);
        san_list.push(san);
        curr_board = curr_board.make_move(m);
    }
    san_list.join(" ")
}
