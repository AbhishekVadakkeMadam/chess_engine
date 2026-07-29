// src/magic.rs

use std::sync::OnceLock;

pub const ROOK_TABLE_SIZE: usize = 102400;
pub const BISHOP_TABLE_SIZE: usize = 5248;

pub struct MagicEntry {
    pub mask: u64,
    pub magic: u64,
    pub shift: u8,
    pub offset: usize,
}

pub struct MagicTables {
    pub rook_entries: [MagicEntry; 64],
    pub bishop_entries: [MagicEntry; 64],
    pub rook_attacks: Vec<u64>,
    pub bishop_attacks: Vec<u64>,
}

static MAGIC_TABLES: OnceLock<MagicTables> = OnceLock::new();

// Known, tested magic numbers for chess bitboards
pub const ROOK_MAGICS_CANDIDATE: [u64; 64] = [
    0xa8002c0001080200, 0x6c00019a00010008, 0x0080001000200040, 0x0080001000200040,
    0x0080001000200040, 0x0080001000200040, 0x0080001000200040, 0x0080001000200040,
    0x0000800020004000, 0x0000400020004000, 0x0000800020004000, 0x0000800020004000,
    0x0000800020004000, 0x0000800020004000, 0x0000800020004000, 0x0000800020004000,
    0x0000008000400080, 0x0000004000400080, 0x0000008000400080, 0x0000008000400080,
    0x0000008000400080, 0x0000008000400080, 0x0000008000400080, 0x0000008000400080,
    0x0000000080008000, 0x0000000040008000, 0x0000000080008000, 0x0000000080008000,
    0x0000000080008000, 0x0000000080008000, 0x0000000080008000, 0x0000000080008000,
    0x0000000000801000, 0x0000000000401000, 0x0000000000801000, 0x0000000000801000,
    0x0000000000801000, 0x0000000000801000, 0x0000000000801000, 0x0000000000801000,
    0x0000000000008020, 0x0000000000004020, 0x0000000000008020, 0x0000000000008020,
    0x0000000000008020, 0x0000000000008020, 0x0000000000008020, 0x0000000000008020,
    0x0000000000000080, 0x0000000000000040, 0x0000000000000080, 0x0000000000000080,
    0x0000000000000080, 0x0000000000000080, 0x0000000000000080, 0x0000000000000080,
    0x0080000000000000, 0x0040000000000000, 0x0080000000000000, 0x0080000000000000,
    0x0080000000000000, 0x0080000000000000, 0x0080000000000000, 0x0080000000000000,
];

pub const BISHOP_MAGICS_CANDIDATE: [u64; 64] = [
    0x0004000400401000, 0x0004004010002000, 0x0000401000200040, 0x0000100020004000,
    0x0000200040008000, 0x0000400080010000, 0x0000800100004000, 0x0000010000400000,
    0x0000004010002000, 0x0000004000200040, 0x0000001000200040, 0x0000000200040000,
    0x0000000400080000, 0x0000000800100000, 0x0000001000200000, 0x0000000040000000,
    0x0000000020004000, 0x0000000020004000, 0x0000000002000400, 0x0000000004000800,
    0x0000000008001000, 0x0000000010002000, 0x0000000020004000, 0x0000000000400000,
    0x0000000000080200, 0x0000000000080200, 0x0000000000040100, 0x0000000000080200,
    0x0000000000100400, 0x0000000000200800, 0x0000000000401000, 0x0000000000802000,
    0x0000000000080200, 0x0000000000080200, 0x0000000000040100, 0x0000000000080200,
    0x0000000000100400, 0x0000000000200800, 0x0000000000401000, 0x0000000000802000,
    0x0000000002000400, 0x0000000002000400, 0x0000000002000400, 0x0000000004000800,
    0x0000000008001000, 0x0000000010002000, 0x0000000020004000, 0x0000000000400000,
    0x0000004010002000, 0x0000004000200040, 0x0000001000200040, 0x0000000200040000,
    0x0000000400080000, 0x0000000800100000, 0x0000001000200000, 0x0000000040000000,
    0x0004000400401000, 0x0004004010002000, 0x0000401000200040, 0x0000100020004000,
    0x0000200040008000, 0x0000400080010000, 0x0000800100004000, 0x0000010000400000,
];

// Helper to mask rook relevant occupancy bits (excluding outer edges)
pub fn mask_rook_attacks(sq: usize) -> u64 {
    let mut attacks = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    for r_i in (r + 1)..7 { attacks |= 1u64 << (r_i * 8 + f); }
    for r_i in 1..r { attacks |= 1u64 << (r_i * 8 + f); }
    for f_i in (f + 1)..7 { attacks |= 1u64 << (r * 8 + f_i); }
    for f_i in 1..f { attacks |= 1u64 << (r * 8 + f_i); }

    attacks
}

// Helper to mask bishop relevant occupancy bits (excluding outer edges)
pub fn mask_bishop_attacks(sq: usize) -> u64 {
    let mut attacks = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    let mut r_i = r + 1; let mut f_i = f + 1;
    while r_i <= 6 && f_i <= 6 { attacks |= 1u64 << (r_i * 8 + f_i); r_i += 1; f_i += 1; }

    let mut r_i = r + 1; let mut f_i = f - 1;
    while r_i <= 6 && f_i >= 1 { attacks |= 1u64 << (r_i * 8 + f_i); r_i += 1; f_i -= 1; }

    let mut r_i = r - 1; let mut f_i = f + 1;
    while r_i >= 1 && f_i <= 6 { attacks |= 1u64 << (r_i * 8 + f_i); r_i -= 1; f_i += 1; }

    let mut r_i = r - 1; let mut f_i = f - 1;
    while r_i >= 1 && f_i >= 1 { attacks |= 1u64 << (r_i * 8 + f_i); r_i -= 1; f_i -= 1; }

    attacks
}

// Classical on-the-fly ray attack generation for Rook
pub fn rook_attacks_on_the_fly(sq: usize, occ: u64) -> u64 {
    let mut attacks = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    for r_i in (r + 1)..=7 {
        let s = r_i * 8 + f;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
    }
    for r_i in (0..r).rev() {
        let s = r_i * 8 + f;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
    }
    for f_i in (f + 1)..=7 {
        let s = r * 8 + f_i;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
    }
    for f_i in (0..f).rev() {
        let s = r * 8 + f_i;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
    }

    attacks
}

// Classical on-the-fly ray attack generation for Bishop
pub fn bishop_attacks_on_the_fly(sq: usize, occ: u64) -> u64 {
    let mut attacks = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    let mut r_i = r + 1; let mut f_i = f + 1;
    while r_i <= 7 && f_i <= 7 {
        let s = r_i * 8 + f_i;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
        r_i += 1; f_i += 1;
    }

    let mut r_i = r + 1; let mut f_i = f - 1;
    while r_i <= 7 && f_i >= 0 {
        let s = r_i * 8 + f_i;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
        r_i += 1; f_i -= 1;
    }

    let mut r_i = r - 1; let mut f_i = f + 1;
    while r_i >= 0 && f_i <= 7 {
        let s = r_i * 8 + f_i;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
        r_i -= 1; f_i += 1;
    }

    let mut r_i = r - 1; let mut f_i = f - 1;
    while r_i >= 0 && f_i >= 0 {
        let s = r_i * 8 + f_i;
        attacks |= 1u64 << s;
        if (occ & (1u64 << s)) != 0 { break; }
        r_i -= 1; f_i -= 1;
    }

    attacks
}

// Map index (0..1<<relevant_bits) to occupancy subset
#[inline(always)]
pub fn set_occupancy(index: usize, bits_in_mask: u32, mut mask: u64) -> u64 {
    let mut occupancy = 0u64;
    for i in 0..bits_in_mask {
        let square = mask.trailing_zeros();
        mask &= mask - 1;
        if (index & (1 << i)) != 0 {
            occupancy |= 1u64 << square;
        }
    }
    occupancy
}

// PRNG for magic number generation (SplitMix64)
struct Prng {
    state: u64,
}

impl Prng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    fn random_magic(&mut self) -> u64 {
        self.next_u64() & self.next_u64() & self.next_u64()
    }
}

fn find_magic_number(
    sq: usize,
    bits: u32,
    is_bishop: bool,
    candidate: u64,
    mask: u64,
    occupancies: &[u64],
    attacks: &[u64],
) -> u64 {
    let num_subsets = 1usize << bits;
    let shift = (64 - bits) as u8;

    // First, test candidate magic
    let mut test_table = vec![0u64; num_subsets];
    let mut candidate_valid = true;

    for i in 0..num_subsets {
        let idx = (occupancies[i].wrapping_mul(candidate) >> shift) as usize;
        if test_table[idx] == 0 {
            test_table[idx] = attacks[i];
        } else if test_table[idx] != attacks[i] {
            candidate_valid = false;
            break;
        }
    }

    if candidate_valid {
        return candidate;
    }

    // Fallback: search for valid magic number using PRNG
    let mut rng = Prng::new(0x123456789abcdef + sq as u64 + if is_bishop { 100 } else { 0 });
    loop {
        let magic = rng.random_magic();
        if (mask.wrapping_mul(magic) & 0xFF00000000000000).count_ones() < 6 {
            continue;
        }

        let mut table = vec![0u64; num_subsets];
        let mut fail = false;

        for i in 0..num_subsets {
            let idx = (occupancies[i].wrapping_mul(magic) >> shift) as usize;
            if table[idx] == 0 {
                table[idx] = attacks[i];
            } else if table[idx] != attacks[i] {
                fail = true;
                break;
            }
        }

        if !fail {
            return magic;
        }
    }
}

pub fn init_magics() -> MagicTables {
    let mut rook_entries = [const { MagicEntry { mask: 0, magic: 0, shift: 0, offset: 0 } }; 64];
    let mut bishop_entries = [const { MagicEntry { mask: 0, magic: 0, shift: 0, offset: 0 } }; 64];

    let mut rook_attacks = vec![0u64; ROOK_TABLE_SIZE];
    let mut bishop_attacks = vec![0u64; BISHOP_TABLE_SIZE];

    let mut rook_offset = 0;
    let mut bishop_offset = 0;

    // 1. Initialize Rook Magics
    for sq in 0..64 {
        let mask = mask_rook_attacks(sq);
        let bits = mask.count_ones();
        let num_subsets = 1usize << bits;
        let shift = (64 - bits) as u8;

        let mut occupancies = vec![0u64; num_subsets];
        let mut attacks = vec![0u64; num_subsets];

        for i in 0..num_subsets {
            occupancies[i] = set_occupancy(i, bits, mask);
            attacks[i] = rook_attacks_on_the_fly(sq, occupancies[i]);
        }

        let magic = find_magic_number(
            sq,
            bits,
            false,
            ROOK_MAGICS_CANDIDATE[sq],
            mask,
            &occupancies,
            &attacks,
        );

        rook_entries[sq] = MagicEntry {
            mask,
            magic,
            shift,
            offset: rook_offset,
        };

        for i in 0..num_subsets {
            let idx = (occupancies[i].wrapping_mul(magic) >> shift) as usize;
            rook_attacks[rook_offset + idx] = attacks[i];
        }

        rook_offset += num_subsets;
    }

    // 2. Initialize Bishop Magics
    for sq in 0..64 {
        let mask = mask_bishop_attacks(sq);
        let bits = mask.count_ones();
        let num_subsets = 1usize << bits;
        let shift = (64 - bits) as u8;

        let mut occupancies = vec![0u64; num_subsets];
        let mut attacks = vec![0u64; num_subsets];

        for i in 0..num_subsets {
            occupancies[i] = set_occupancy(i, bits, mask);
            attacks[i] = bishop_attacks_on_the_fly(sq, occupancies[i]);
        }

        let magic = find_magic_number(
            sq,
            bits,
            true,
            BISHOP_MAGICS_CANDIDATE[sq],
            mask,
            &occupancies,
            &attacks,
        );

        bishop_entries[sq] = MagicEntry {
            mask,
            magic,
            shift,
            offset: bishop_offset,
        };

        for i in 0..num_subsets {
            let idx = (occupancies[i].wrapping_mul(magic) >> shift) as usize;
            bishop_attacks[bishop_offset + idx] = attacks[i];
        }

        bishop_offset += num_subsets;
    }

    MagicTables {
        rook_entries,
        bishop_entries,
        rook_attacks,
        bishop_attacks,
    }
}

#[inline(always)]
pub fn get_magic_tables() -> &'static MagicTables {
    MAGIC_TABLES.get_or_init(init_magics)
}

#[inline(always)]
pub fn get_rook_attacks(sq: usize, occ: u64) -> u64 {
    let tables = get_magic_tables();
    let entry = &tables.rook_entries[sq];
    let masked_occ = occ & entry.mask;
    let idx = (masked_occ.wrapping_mul(entry.magic) >> entry.shift) as usize;
    tables.rook_attacks[entry.offset + idx]
}

#[inline(always)]
pub fn get_bishop_attacks(sq: usize, occ: u64) -> u64 {
    let tables = get_magic_tables();
    let entry = &tables.bishop_entries[sq];
    let masked_occ = occ & entry.mask;
    let idx = (masked_occ.wrapping_mul(entry.magic) >> entry.shift) as usize;
    tables.bishop_attacks[entry.offset + idx]
}

#[inline(always)]
pub fn get_queen_attacks(sq: usize, occ: u64) -> u64 {
    get_rook_attacks(sq, occ) | get_bishop_attacks(sq, occ)
}
