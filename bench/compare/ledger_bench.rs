use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

#[allow(dead_code)]
#[derive(Clone, Copy)]
struct Account {
    id: u128,
    ledger: u32,
    code: u16,
    flags: u16,
    debits_posted: u128,
    credits_posted: u128,
    timestamp: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Transfer {
    id: u128,
    debit_id: u128,
    credit_id: u128,
    amount: u128,
    ledger: u32,
    code: u16,
    timestamp: u64,
}

struct Ledger {
    accounts: HashMap<u128, Account>,
    transfers: HashMap<u128, Transfer>,
    last_ts: u64,
}

impl Ledger {
    fn new() -> Self {
        Self {
            accounts: HashMap::new(),
            transfers: HashMap::new(),
            last_ts: 0,
        }
    }

    fn create_account(&mut self, a: Account) -> Result<(), &'static str> {
        if a.id == 0 || a.timestamp == 0 || a.timestamp <= self.last_ts {
            return Err("invalid");
        }
        if self.accounts.contains_key(&a.id) {
            return Err("exists");
        }
        self.accounts.insert(a.id, a);
        self.last_ts = a.timestamp;
        Ok(())
    }

    fn post_transfers(&mut self, batch: &[Transfer]) -> usize {
        let mut errs = 0usize;
        for &tx in batch {
            if tx.id == 0
                || tx.amount == 0
                || tx.debit_id == tx.credit_id
                || tx.timestamp == 0
                || tx.timestamp <= self.last_ts
            {
                errs += 1;
                continue;
            }
            if let Some(prev) = self.transfers.get(&tx.id) {
                if prev.debit_id != tx.debit_id
                    || prev.credit_id != tx.credit_id
                    || prev.amount != tx.amount
                    || prev.ledger != tx.ledger
                    || prev.code != tx.code
                {
                    errs += 1;
                }
                continue;
            }
            let (d_ledger, c_ledger) = match (
                self.accounts.get(&tx.debit_id),
                self.accounts.get(&tx.credit_id),
            ) {
                (Some(d), Some(c)) => (d.ledger, c.ledger),
                _ => {
                    errs += 1;
                    continue;
                }
            };
            if d_ledger != tx.ledger || c_ledger != tx.ledger {
                errs += 1;
                continue;
            }
            let d = self.accounts.get_mut(&tx.debit_id).unwrap();
            let next_d = match d.debits_posted.checked_add(tx.amount) {
                Some(v) => v,
                None => {
                    errs += 1;
                    continue;
                }
            };
            d.debits_posted = next_d;
            let c = self.accounts.get_mut(&tx.credit_id).unwrap();
            c.credits_posted = c.credits_posted.checked_add(tx.amount).unwrap();
            self.transfers.insert(tx.id, tx);
            self.last_ts = tx.timestamp;
        }
        errs
    }
}

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = (crc >> 8) ^ CRC32_TABLE[((crc ^ b as u32) & 0xFF) as usize];
    }
    !crc
}

fn encode_transfer_frame(tx: &Transfer, seq: u64, prev_crc: u32, out: &mut Vec<u8>) -> u32 {
    let start = out.len();
    let payload_len = 104u32;
    let mut hdr = [0u8; 24];
    hdr[0..4].copy_from_slice(b"BLWL");
    hdr[4] = 2;
    hdr[5] = 2;
    hdr[8..12].copy_from_slice(&payload_len.to_le_bytes());
    hdr[12..20].copy_from_slice(&seq.to_le_bytes());
    hdr[20..24].copy_from_slice(&prev_crc.to_le_bytes());
    let hcrc = (crc32_ieee(&hdr) & 0xFFFF) as u16;
    hdr[6..8].copy_from_slice(&hcrc.to_le_bytes());
    out.extend_from_slice(&hdr);
    out.extend_from_slice(&tx.id.to_le_bytes());
    out.extend_from_slice(&tx.debit_id.to_le_bytes());
    out.extend_from_slice(&tx.credit_id.to_le_bytes());
    out.extend_from_slice(&tx.amount.to_le_bytes());
    out.extend_from_slice(&0u128.to_le_bytes());
    out.extend_from_slice(&tx.ledger.to_le_bytes());
    out.extend_from_slice(&tx.code.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&tx.timestamp.to_le_bytes());
    let fcrc = crc32_ieee(&out[start..]);
    out.extend_from_slice(&fcrc.to_le_bytes());
    fcrc
}

fn scan_wal(buf: &[u8]) -> usize {
    let mut pos = 0usize;
    let mut expected_seq = 1u64;
    let mut expected_prev = 0u32;
    let mut count = 0usize;
    while pos < buf.len() {
        let mut hdr = [0u8; 24];
        hdr.copy_from_slice(&buf[pos..pos + 24]);
        assert_eq!(&hdr[0..4], b"BLWL");
        let got_hcrc = u16::from_le_bytes([hdr[6], hdr[7]]);
        hdr[6] = 0;
        hdr[7] = 0;
        assert_eq!((crc32_ieee(&hdr) & 0xFFFF) as u16, got_hcrc);
        let plen = u32::from_le_bytes(hdr[8..12].try_into().unwrap()) as usize;
        let seq = u64::from_le_bytes(hdr[12..20].try_into().unwrap());
        let prev = u32::from_le_bytes(hdr[20..24].try_into().unwrap());
        assert_eq!(seq, expected_seq);
        assert_eq!(prev, expected_prev);
        let body_end = pos + 24 + plen;
        let got_crc = u32::from_le_bytes(buf[body_end..body_end + 4].try_into().unwrap());
        assert_eq!(crc32_ieee(&buf[pos..body_end]), got_crc);
        expected_seq += 1;
        expected_prev = got_crc;
        pos = body_end + 4;
        count += 1;
    }
    count
}

fn bench<F: FnMut() -> u64>(name: &str, iters: usize, samples: usize, mut f: F) {
    for _ in 0..100 {
        black_box(f());
    }
    let mut ns_per_iter = Vec::with_capacity(samples);
    let mut acc = 0u64;
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..iters {
            acc = acc.wrapping_add(f());
        }
        let dt = t0.elapsed().as_nanos() as f64 / iters as f64;
        ns_per_iter.push(dt);
    }
    black_box(acc);
    ns_per_iter.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = ns_per_iter[samples / 2];
    println!("{name}: median={med:.1} ns/iter");
}

fn main() {
    bench("rust_post_batch_100", 5_000, 15, || {
        let mut l = Ledger::new();
        l.create_account(Account { id: 1, ledger: 1, code: 1, flags: 0, debits_posted: 0, credits_posted: 0, timestamp: 1 }).unwrap();
        l.create_account(Account { id: 2, ledger: 1, code: 1, flags: 0, debits_posted: 0, credits_posted: 0, timestamp: 2 }).unwrap();
        let mut batch = Vec::with_capacity(100);
        for i in 0..100u64 {
            let id = i + 10;
            batch.push(Transfer { id: id as u128, debit_id: 1, credit_id: 2, amount: 500, ledger: 1, code: 1, timestamp: id });
        }
        let errs = l.post_transfers(&batch);
        assert_eq!(errs, 0);
        l.transfers.len() as u64
    });

    let mut wal_buf = Vec::with_capacity(16_384);
    bench("rust_wal_roundtrip_100", 2_000, 15, || {
        wal_buf.clear();
        let mut prev = 0u32;
        for i in 0..100u64 {
            let id = i + 1;
            let tx = Transfer { id: id as u128, debit_id: 1, credit_id: 2, amount: (1000 + i) as u128, ledger: 1, code: 1, timestamp: id };
            prev = encode_transfer_frame(&tx, id, prev, &mut wal_buf);
        }
        let n = scan_wal(&wal_buf);
        assert_eq!(n, 100);
        n as u64
    });
}
