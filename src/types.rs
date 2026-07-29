// src/types.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline(always)]
    pub fn opposite(self) -> Self {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceType {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl PieceType {
    pub const ALL: [PieceType; 6] = [
        PieceType::Pawn,
        PieceType::Knight,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::Queen,
        PieceType::King,
    ];

    pub fn to_char(self, color: Color) -> char {
        let c = match self {
            PieceType::Pawn => 'p',
            PieceType::Knight => 'n',
            PieceType::Bishop => 'b',
            PieceType::Rook => 'r',
            PieceType::Queen => 'q',
            PieceType::King => 'k',
        };
        if color == Color::White {
            c.to_ascii_uppercase()
        } else {
            c
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub piece: PieceType,
    pub promotion: Option<PieceType>,
    pub is_capture: bool,
    pub is_double_push: bool,
    pub is_en_passant: bool,
    pub is_castle: bool,
}

impl Move {
    pub fn new(from: u8, to: u8, piece: PieceType) -> Self {
        Self {
            from,
            to,
            piece,
            promotion: None,
            is_capture: false,
            is_double_push: false,
            is_en_passant: false,
            is_castle: false,
        }
    }

    pub fn uci(&self) -> String {
        let from_str = square_to_string(self.from);
        let to_str = square_to_string(self.to);
        let promo_str = match self.promotion {
            Some(PieceType::Queen) => "q",
            Some(PieceType::Rook) => "r",
            Some(PieceType::Bishop) => "b",
            Some(PieceType::Knight) => "n",
            _ => "",
        };
        format!("{}{}{}", from_str, to_str, promo_str)
    }
}

#[inline(always)]
pub fn get_bit(bb: u64, sq: u8) -> bool {
    (bb & (1u64 << sq)) != 0
}

#[inline(always)]
pub fn set_bit(bb: &mut u64, sq: u8) {
    *bb |= 1u64 << sq;
}

#[inline(always)]
pub fn clear_bit(bb: &mut u64, sq: u8) {
    *bb &= !(1u64 << sq);
}

#[inline(always)]
pub fn pop_lsb(bb: &mut u64) -> u8 {
    let lsb = bb.trailing_zeros() as u8;
    *bb &= *bb - 1;
    lsb
}

pub fn square_to_string(sq: u8) -> String {
    let file = (sq % 8) as u8;
    let rank = (sq / 8) as u8;
    format!("{}{}", (b'a' + file) as char, (b'1' + rank) as char)
}

pub fn string_to_square(s: &str) -> Option<u8> {
    if s.len() < 2 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[0] < b'a' || bytes[0] > b'h' || bytes[1] < b'1' || bytes[1] > b'8' {
        return None;
    }
    let file = bytes[0] - b'a';
    let rank = bytes[1] - b'1';
    Some(rank * 8 + file)
}
