// src/movegen.rs

use crate::attacks;
use crate::board::*;
use crate::types::*;

pub fn generate_moves(board: &Board) -> Vec<Move> {
    let mut moves = Vec::with_capacity(256);
    generate_pseudo_legal_moves(board, &mut moves);
    moves
}

#[inline(always)]
pub fn generate_pseudo_legal_moves(board: &Board, moves: &mut Vec<Move>) {
    let us = board.side_to_move;
    let them = us.opposite();
    let our_occ = board.color_occupancy(us);
    let their_occ = board.color_occupancy(them);
    let all_occ = our_occ | their_occ;
    let empty = !all_occ;

    // 1. Pawns
    let mut pawns = board.piece_color_occupancy(PieceType::Pawn, us);
    while pawns != 0 {
        let from = pop_lsb(&mut pawns);
        let from_rank = from / 8;

        match us {
            Color::White => {
                // Single Push
                let to = from + 8;
                if get_bit(empty, to) {
                    if to >= 56 {
                        // Promotion
                        for promo in [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight] {
                            let mut m = Move::new(from, to, PieceType::Pawn);
                            m.promotion = Some(promo);
                            moves.push(m);
                        }
                    } else {
                        moves.push(Move::new(from, to, PieceType::Pawn));

                        // Double Push
                        if from_rank == 1 {
                            let double_to = from + 16;
                            if get_bit(empty, double_to) {
                                let mut m = Move::new(from, double_to, PieceType::Pawn);
                                m.is_double_push = true;
                                moves.push(m);
                            }
                        }
                    }
                }

                // Captures
                let mut pawn_caps = attacks::get_pawn_attacks(from as usize, Color::White) & their_occ;
                while pawn_caps != 0 {
                    let to = pop_lsb(&mut pawn_caps);
                    if to >= 56 {
                        for promo in [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight] {
                            let mut m = Move::new(from, to, PieceType::Pawn);
                            m.promotion = Some(promo);
                            m.is_capture = true;
                            moves.push(m);
                        }
                    } else {
                        let mut m = Move::new(from, to, PieceType::Pawn);
                        m.is_capture = true;
                        moves.push(m);
                    }
                }

                // En Passant
                if let Some(ep_sq) = board.en_passant {
                    let ep_mask = 1u64 << ep_sq;
                    if (attacks::get_pawn_attacks(from as usize, Color::White) & ep_mask) != 0 {
                        let mut m = Move::new(from, ep_sq, PieceType::Pawn);
                        m.is_capture = true;
                        m.is_en_passant = true;
                        moves.push(m);
                    }
                }
            }
            Color::Black => {
                // Single Push
                let to = from - 8;
                if get_bit(empty, to) {
                    if to < 8 {
                        // Promotion
                        for promo in [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight] {
                            let mut m = Move::new(from, to, PieceType::Pawn);
                            m.promotion = Some(promo);
                            moves.push(m);
                        }
                    } else {
                        moves.push(Move::new(from, to, PieceType::Pawn));

                        // Double Push
                        if from_rank == 6 {
                            let double_to = from - 16;
                            if get_bit(empty, double_to) {
                                let mut m = Move::new(from, double_to, PieceType::Pawn);
                                m.is_double_push = true;
                                moves.push(m);
                            }
                        }
                    }
                }

                // Captures
                let mut pawn_caps = attacks::get_pawn_attacks(from as usize, Color::Black) & their_occ;
                while pawn_caps != 0 {
                    let to = pop_lsb(&mut pawn_caps);
                    if to < 8 {
                        for promo in [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight] {
                            let mut m = Move::new(from, to, PieceType::Pawn);
                            m.promotion = Some(promo);
                            m.is_capture = true;
                            moves.push(m);
                        }
                    } else {
                        let mut m = Move::new(from, to, PieceType::Pawn);
                        m.is_capture = true;
                        moves.push(m);
                    }
                }

                // En Passant
                if let Some(ep_sq) = board.en_passant {
                    let ep_mask = 1u64 << ep_sq;
                    if (attacks::get_pawn_attacks(from as usize, Color::Black) & ep_mask) != 0 {
                        let mut m = Move::new(from, ep_sq, PieceType::Pawn);
                        m.is_capture = true;
                        m.is_en_passant = true;
                        moves.push(m);
                    }
                }
            }
        }
    }

    // 2. Knights
    let mut knights = board.piece_color_occupancy(PieceType::Knight, us);
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut targets = attacks::get_knight_attacks(from as usize) & !our_occ;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            let mut m = Move::new(from, to, PieceType::Knight);
            m.is_capture = get_bit(their_occ, to);
            moves.push(m);
        }
    }

    // 3. Bishops
    let mut bishops = board.piece_color_occupancy(PieceType::Bishop, us);
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut targets = attacks::get_bishop_attacks(from as usize, all_occ) & !our_occ;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            let mut m = Move::new(from, to, PieceType::Bishop);
            m.is_capture = get_bit(their_occ, to);
            moves.push(m);
        }
    }

    // 4. Rooks
    let mut rooks = board.piece_color_occupancy(PieceType::Rook, us);
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut targets = attacks::get_rook_attacks(from as usize, all_occ) & !our_occ;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            let mut m = Move::new(from, to, PieceType::Rook);
            m.is_capture = get_bit(their_occ, to);
            moves.push(m);
        }
    }

    // 5. Queens
    let mut queens = board.piece_color_occupancy(PieceType::Queen, us);
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut targets = attacks::get_queen_attacks(from as usize, all_occ) & !our_occ;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            let mut m = Move::new(from, to, PieceType::Queen);
            m.is_capture = get_bit(their_occ, to);
            moves.push(m);
        }
    }

    // 6. King
    let mut kings = board.piece_color_occupancy(PieceType::King, us);
    if kings != 0 {
        let from = pop_lsb(&mut kings);
        let mut targets = attacks::get_king_attacks(from as usize) & !our_occ;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            let mut m = Move::new(from, to, PieceType::King);
            m.is_capture = get_bit(their_occ, to);
            moves.push(m);
        }

        // Castling
        match us {
            Color::White => {
                if from == 4 { // E1
                    // White Kingside (O-O)
                    if (board.castling_rights & CASTLE_WHITE_KING) != 0 {
                        let path = (1u64 << 5) | (1u64 << 6); // F1, G1
                        if (all_occ & path) == 0 {
                            let mut m = Move::new(4, 6, PieceType::King);
                            m.is_castle = true;
                            moves.push(m);
                        }
                    }
                    // White Queenside (O-O-O)
                    if (board.castling_rights & CASTLE_WHITE_QUEEN) != 0 {
                        let path = (1u64 << 1) | (1u64 << 2) | (1u64 << 3); // B1, C1, D1
                        if (all_occ & path) == 0 {
                            let mut m = Move::new(4, 2, PieceType::King);
                            m.is_castle = true;
                            moves.push(m);
                        }
                    }
                }
            }
            Color::Black => {
                if from == 60 { // E8
                    // Black Kingside (O-O)
                    if (board.castling_rights & CASTLE_BLACK_KING) != 0 {
                        let path = (1u64 << 61) | (1u64 << 62); // F8, G8
                        if (all_occ & path) == 0 {
                            let mut m = Move::new(60, 62, PieceType::King);
                            m.is_castle = true;
                            moves.push(m);
                        }
                    }
                    // Black Queenside (O-O-O)
                    if (board.castling_rights & CASTLE_BLACK_QUEEN) != 0 {
                        let path = (1u64 << 57) | (1u64 << 58) | (1u64 << 59); // B8, C8, D8
                        if (all_occ & path) == 0 {
                            let mut m = Move::new(60, 58, PieceType::King);
                            m.is_castle = true;
                            moves.push(m);
                        }
                    }
                }
            }
        }
    }
}

pub fn is_square_attacked(board: &Board, sq: u8, attacker: Color) -> bool {
    let sq_usize = sq as usize;
    let occ = board.occupancy();
    let defender = attacker.opposite();

    // 1. Pawns
    let pawn_attacks = attacks::get_pawn_attacks(sq_usize, defender);
    if (pawn_attacks & board.piece_color_occupancy(PieceType::Pawn, attacker)) != 0 {
        return true;
    }

    // 2. Knights
    let knight_attacks = attacks::get_knight_attacks(sq_usize);
    if (knight_attacks & board.piece_color_occupancy(PieceType::Knight, attacker)) != 0 {
        return true;
    }

    // 3. Bishops & Queens
    let bishop_attacks = attacks::get_bishop_attacks(sq_usize, occ);
    let diag_attackers = board.piece_color_occupancy(PieceType::Bishop, attacker)
        | board.piece_color_occupancy(PieceType::Queen, attacker);
    if (bishop_attacks & diag_attackers) != 0 {
        return true;
    }

    // 4. Rooks & Queens
    let rook_attacks = attacks::get_rook_attacks(sq_usize, occ);
    let ortho_attackers = board.piece_color_occupancy(PieceType::Rook, attacker)
        | board.piece_color_occupancy(PieceType::Queen, attacker);
    if (rook_attacks & ortho_attackers) != 0 {
        return true;
    }

    // 5. King
    let king_attacks = attacks::get_king_attacks(sq_usize);
    if (king_attacks & board.piece_color_occupancy(PieceType::King, attacker)) != 0 {
        return true;
    }

    false
}
