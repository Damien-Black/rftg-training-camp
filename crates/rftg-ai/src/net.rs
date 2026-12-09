//! Neural network (port of `net.c` / `net.h`).
#![allow(clippy::needless_range_loop)]

use std::path::Path;

/// Maximum number of stored past inputs (C `PAST_MAX`).
pub const PAST_MAX: usize = 120;

/// C `RAND_MAX` of the LCG used by [`init_weight`].
const RAND_MAX: u32 = 32767;

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("network file format error: {0}")]
    Format(String),
}

/// A one-hidden-layer network (C `net`). Field layout mirrors the C struct;
/// 2-D arrays are `Vec<Vec<f64>>` indexed the same way as in C.
///
/// `input_name[i]` empty string stands for the C `NULL` (unset) name.
/// `past_input` holds exactly `num_past` rows; `past_input_player` has
/// `PAST_MAX` entries as in C.
#[derive(Clone, Debug, Default)]
pub struct Net {
    pub alpha: f64,
    pub error: f64,
    pub num_error: f64,
    pub num_inputs: i32,
    pub num_hidden: i32,
    pub num_output: i32,
    pub hidden_weight: Vec<Vec<f64>>,
    pub hidden_delta: Vec<Vec<f64>>,
    pub output_weight: Vec<Vec<f64>>,
    pub output_delta: Vec<Vec<f64>>,
    pub hidden_sum: Vec<f64>,
    pub hidden_error: Vec<f64>,
    pub input_value: Vec<f64>,
    pub prev_input: Vec<f64>,
    pub hidden_result: Vec<f64>,
    pub net_result: Vec<f64>,
    pub win_prob: Vec<f64>,
    pub prob_sum: f64,
    pub past_input: Vec<Vec<f64>>,
    pub past_input_player: Vec<i32>,
    pub num_past: i32,
    pub num_training: i32,
    pub input_name: Vec<String>,
    /// State of the C `rand()` replacement used for initial weights
    /// (replaces the process-global libc seed; parity for freshly created
    /// nets is not expected).
    pub rand_seed: u32,
}

/// Deterministic replacement for C `rand()` (the classic portable LCG,
/// `RAND_MAX == 32767`).
fn c_rand(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
    (*seed / 65536) % 32768
}

/// C `init_weight`: create a random weight value.
pub fn init_weight(seed: &mut u32) -> f64 {
    0.2 * c_rand(seed) as f64 / RAND_MAX as f64 - 0.1
}

/// Normalize a number using a 'sigmoid' function (C `sigmoid`).
fn sigmoid(x: f64) -> f64 {
    x.tanh()
}

/// Format like C `printf("%.12le", x)`.
fn fmt_c_e12(x: f64) -> String {
    if x.is_nan() {
        return if x.is_sign_negative() { "-nan".into() } else { "nan".into() };
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf".into() } else { "inf".into() };
    }
    let s = format!("{:.12e}", x);
    let (mant, exp) = s.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent value");
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{}e{}{:02}", mant, sign, exp.unsigned_abs())
}

/// Minimal reimplementation of the stdio/scanf behaviour `load_net` relies on.
struct Scanner<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Scanner { buf, pos: 0 }
    }

    /// scanf whitespace directive: skip any amount of whitespace.
    fn skip_ws(&mut self) {
        while self.pos < self.buf.len() && is_c_space(self.buf[self.pos]) {
            self.pos += 1;
        }
    }

    /// scanf `%d`.
    fn scan_int(&mut self) -> Option<i32> {
        self.skip_ws();
        let start = self.pos;
        let mut p = self.pos;
        if p < self.buf.len() && (self.buf[p] == b'+' || self.buf[p] == b'-') {
            p += 1;
        }
        let ds = p;
        while p < self.buf.len() && self.buf[p].is_ascii_digit() {
            p += 1;
        }
        if p == ds {
            return None;
        }
        self.pos = p;
        let s = std::str::from_utf8(&self.buf[start..p]).ok()?;
        // Out-of-range values are undefined in C; wrap like a long → int store.
        let v: i128 = s.parse().unwrap_or(0);
        Some(v as i64 as i32)
    }

    /// scanf `%lf`.
    fn scan_double(&mut self) -> Option<f64> {
        self.skip_ws();
        let b = self.buf;
        let start = self.pos;
        let mut p = start;
        let mut neg = false;
        if p < b.len() && (b[p] == b'+' || b[p] == b'-') {
            neg = b[p] == b'-';
            p += 1;
        }
        // inf / nan
        let rest = &b[p..];
        let lower = |n: usize| -> Vec<u8> {
            rest.iter().take(n).map(|c| c.to_ascii_lowercase()).collect()
        };
        if lower(8) == b"infinity" {
            self.pos = p + 8;
            return Some(if neg { f64::NEG_INFINITY } else { f64::INFINITY });
        }
        if lower(3) == b"inf" {
            self.pos = p + 3;
            return Some(if neg { f64::NEG_INFINITY } else { f64::INFINITY });
        }
        if lower(3) == b"nan" {
            self.pos = p + 3;
            return Some(if neg { -f64::NAN } else { f64::NAN });
        }
        let mut digits = 0;
        while p < b.len() && b[p].is_ascii_digit() {
            p += 1;
            digits += 1;
        }
        if p < b.len() && b[p] == b'.' {
            p += 1;
            while p < b.len() && b[p].is_ascii_digit() {
                p += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return None;
        }
        if p < b.len() && (b[p] == b'e' || b[p] == b'E') {
            let mut q = p + 1;
            if q < b.len() && (b[q] == b'+' || b[q] == b'-') {
                q += 1;
            }
            let es = q;
            while q < b.len() && b[q].is_ascii_digit() {
                q += 1;
            }
            if q > es {
                p = q;
            }
        }
        self.pos = p;
        let s = std::str::from_utf8(&b[start..p]).ok()?;
        s.parse::<f64>().ok()
    }

    /// C `fgets(buf, n, f)`: at most `n - 1` bytes, stopping after a newline.
    fn fgets(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.pos >= self.buf.len() {
            return None;
        }
        let start = self.pos;
        while self.pos < self.buf.len() && self.pos - start < n - 1 {
            let c = self.buf[self.pos];
            self.pos += 1;
            if c == b'\n' {
                break;
            }
        }
        Some(&self.buf[start..self.pos])
    }
}

fn is_c_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

fn fmt_err(msg: &str) -> NetError {
    NetError::Format(msg.to_string())
}

impl Net {
    /// C `make_learner`.
    pub fn make_learner(&mut self, input: i32, hidden: i32, output: i32) {
        let (iu, hu, ou) = (input as usize, hidden as usize, output as usize);

        self.num_output = output;
        self.num_inputs = input;
        self.num_hidden = hidden;

        self.error = 0.0;
        self.num_error = 0.0;

        self.input_value = vec![0.0; iu + 1];
        self.prev_input = vec![0.0; iu + 1];
        self.hidden_sum = vec![0.0; hu];
        self.hidden_result = vec![0.0; hu + 1];
        self.hidden_error = vec![0.0; hu];
        self.net_result = vec![0.0; ou];
        self.win_prob = vec![0.0; ou];

        /* Last input and hidden result are always 1 (for bias) */
        self.input_value[iu] = 1.0;
        self.hidden_result[hu] = 1.0;

        self.hidden_weight = Vec::with_capacity(iu + 1);
        self.hidden_delta = Vec::with_capacity(iu + 1);
        for _ in 0..iu + 1 {
            let mut row = vec![0.0; hu];
            for j in 0..hu {
                row[j] = init_weight(&mut self.rand_seed);
            }
            self.hidden_weight.push(row);
            self.hidden_delta.push(vec![0.0; hu]);
        }

        self.output_weight = Vec::with_capacity(hu + 1);
        self.output_delta = Vec::with_capacity(hu + 1);
        for _ in 0..hu + 1 {
            let mut row = vec![0.0; ou];
            for j in 0..ou {
                row[j] = init_weight(&mut self.rand_seed);
            }
            self.output_weight.push(row);
            self.output_delta.push(vec![0.0; ou]);
        }

        self.past_input = Vec::with_capacity(PAST_MAX);
        self.past_input_player = vec![0; PAST_MAX];
        self.num_past = 0;
        self.num_training = 0;

        self.input_name = vec![String::new(); iu];
    }

    /// C `compute_net`.
    pub fn compute_net(&mut self) {
        let nh = self.num_hidden as usize;
        let mut adj = 0.0;

        /* Loop over inputs */
        let ni = self.num_inputs as usize + 1;
        let hs = &mut self.hidden_sum[..nh];
        for ((iv, pv), w) in self.input_value[..ni]
            .iter()
            .zip(self.prev_input[..ni].iter_mut())
            .zip(self.hidden_weight[..ni].iter())
        {
            let iv = *iv;
            if iv != *pv {
                let w = &w[..nh];
                let d = iv - *pv;
                if d == 1.0 {
                    for (h, w) in hs.iter_mut().zip(w) {
                        *h += *w;
                    }
                } else if d == -1.0 {
                    for (h, w) in hs.iter_mut().zip(w) {
                        *h -= *w;
                    }
                } else {
                    for (h, w) in hs.iter_mut().zip(w) {
                        *h += *w * d;
                    }
                }
                *pv = iv;
            }
        }

        /* Normalize hidden node results */
        for (r, h) in self.hidden_result[..nh].iter_mut().zip(&self.hidden_sum[..nh]) {
            *r = sigmoid(*h);
        }

        self.prob_sum = 0.0;

        /* Then compute output nodes */
        let no = self.num_output as usize;
        let hr = &self.hidden_result[..nh + 1];
        let ow = &self.output_weight[..nh + 1];
        for i in 0..no {
            let mut sum = 0.0;
            for (r, row) in hr.iter().zip(ow) {
                sum += *r * row[i];
            }
            if i == 0 {
                adj = -sum;
            }
            self.net_result[i] = (sum + adj).exp();
            self.prob_sum += self.net_result[i];
        }

        /* Then compute output probabilities */
        for i in 0..no {
            self.win_prob[i] = self.net_result[i] / self.prob_sum;
        }
    }

    /// C `store_net`.
    pub fn store_net(&mut self, who: i32) {
        if self.num_past as usize == PAST_MAX {
            /* Destroy oldest set, move all inputs up one spot */
            self.past_input.remove(0);
            for i in 0..PAST_MAX - 1 {
                self.past_input_player[i] = self.past_input_player[i + 1];
            }
            self.num_past -= 1;
        }

        let n = self.num_inputs as usize + 1;
        self.past_input.push(self.input_value[..n].to_vec());
        self.past_input_player[self.num_past as usize] = who;
        self.num_past += 1;
    }

    /// C `clear_store`.
    pub fn clear_store(&mut self) {
        self.past_input.clear();
        self.num_past = 0;
    }

    /// C `train_net`.
    pub fn train_net(&mut self, lambda: f64, desired: &[f64]) {
        let no = self.num_output as usize;
        let nh = self.num_hidden as usize;

        self.num_error += lambda;

        /* Loop over output nodes */
        for i in 0..no {
            let error = lambda * (self.win_prob[i] - desired[i]);
            self.error += error * error;

            let deriv = self.win_prob[i] * (1.0 - self.win_prob[i]);

            let mut j = 0;
            while j < nh {
                let corr = -error * self.hidden_result[j] * deriv;
                let mut hderiv = deriv * self.output_weight[j][i];

                for k in 0..no {
                    if i == k {
                        continue;
                    }
                    hderiv -= self.output_weight[j][k] * self.net_result[i] * self.net_result[k]
                        / (self.prob_sum * self.prob_sum);
                }

                self.hidden_error[j] += error * hderiv;
                self.output_delta[j][i] += self.alpha * corr;
                j += 1;
            }

            /* Compute bias weight's correction (j == num_hidden) */
            self.output_delta[j][i] += self.alpha * -error * deriv;
        }

        /* Hidden weight correction factors */
        let mut hidden_corr = vec![0.0f64; nh];
        for i in 0..nh {
            let deriv = 1.0 - (self.hidden_result[i] * self.hidden_result[i]);
            hidden_corr[i] = deriv * -self.hidden_error[i] * self.alpha;
        }

        /* Loop over inputs */
        let ni = self.num_inputs as usize + 1;
        let hc = &hidden_corr[..nh];
        for (iv, row) in self.input_value[..ni].iter().zip(self.hidden_delta[..ni].iter_mut()) {
            let iv = *iv;
            if iv == 0.0 {
                continue;
            }
            for (d, c) in row[..nh].iter_mut().zip(hc) {
                *d += *c * iv;
            }
        }

        for i in 0..nh {
            self.hidden_error[i] = 0.0;
            self.hidden_sum[i] = 0.0;
        }

        let n = self.num_inputs as usize + 1;
        for v in &mut self.prev_input[..n] {
            *v = 0.0;
        }
    }

    /// C `apply_training`.
    pub fn apply_training(&mut self) {
        for i in 0..self.num_hidden as usize + 1 {
            for j in 0..self.num_output as usize {
                self.output_weight[i][j] += self.output_delta[i][j];
                self.output_delta[i][j] = 0.0;
            }
        }

        let nh = self.num_hidden as usize;
        let ni = self.num_inputs as usize + 1;
        for (w, d) in self.hidden_weight[..ni].iter_mut().zip(self.hidden_delta[..ni].iter_mut()) {
            for (w, d) in w[..nh].iter_mut().zip(d[..nh].iter_mut()) {
                *w += *d;
                *d = 0.0;
            }
        }
    }

    /// C `free_net`.
    pub fn free_net(&mut self) {
        self.input_value = Vec::new();
        self.prev_input = Vec::new();
        self.hidden_sum = Vec::new();
        self.hidden_result = Vec::new();
        self.hidden_error = Vec::new();
        self.net_result = Vec::new();
        self.win_prob = Vec::new();
        self.hidden_weight = Vec::new();
        self.hidden_delta = Vec::new();
        self.output_weight = Vec::new();
        self.output_delta = Vec::new();
        self.clear_store();
        self.past_input = Vec::new();
        self.past_input_player = Vec::new();
        self.input_name = Vec::new();
    }

    /// C `load_net` (returns `Err` where C returned non-zero).
    pub fn load_net(&mut self, fname: &Path) -> Result<(), NetError> {
        let data = std::fs::read(fname)?;
        self.load_net_bytes(&data)
    }

    /// Load from in-memory `.net` text (same format as `load_net`).
    pub fn load_net_str(&mut self, text: &str) -> Result<(), NetError> {
        self.load_net_bytes(text.as_bytes())
    }

    /// Shared parser for `load_net` / `load_net_str` (C `load_net` after
    /// `fopen`). Like the C, fields read before a failure stay modified.
    fn load_net_bytes(&mut self, data: &[u8]) -> Result<(), NetError> {
        let mut sc = Scanner::new(data);

        /* fscanf("%d %d %d\n") */
        let input = sc.scan_int().ok_or_else(|| fmt_err("bad network size"))?;
        let hidden = sc.scan_int().ok_or_else(|| fmt_err("bad network size"))?;
        let output = sc.scan_int().ok_or_else(|| fmt_err("bad network size"))?;
        sc.skip_ws();

        if input != self.num_inputs || hidden != self.num_hidden || output != self.num_output {
            return Err(NetError::Format(format!(
                "network size mismatch: file {} {} {}, expected {} {} {}",
                input, hidden, output, self.num_inputs, self.num_hidden, self.num_output
            )));
        }

        /* fscanf("%d\n") */
        self.num_training = sc.scan_int().ok_or_else(|| fmt_err("bad training count"))?;
        sc.skip_ws();

        /* Loop over input names */
        for i in 0..self.num_inputs as usize {
            let line = sc.fgets(80).ok_or_else(|| fmt_err("missing input name"))?;
            /* Strip newline (C strips the last character unconditionally) */
            let line = &line[..line.len() - 1];
            let name = String::from_utf8_lossy(line).into_owned();

            if !self.input_name[i].is_empty() && name != self.input_name[i] {
                return Err(NetError::Format(format!(
                    "input name mismatch at {}: file '{}', expected '{}'",
                    i, name, self.input_name[i]
                )));
            }
            if self.input_name[i].is_empty() {
                self.input_name[i] = name;
            }
        }

        /* Hidden weights */
        for i in 0..self.num_hidden as usize {
            for j in 0..self.num_inputs as usize + 1 {
                let v = sc.scan_double().ok_or_else(|| fmt_err("bad hidden weight"))?;
                self.hidden_weight[j][i] = v;
                sc.skip_ws();
            }
        }

        /* Output weights */
        for i in 0..self.num_output as usize {
            for j in 0..self.num_hidden as usize + 1 {
                let v = sc.scan_double().ok_or_else(|| fmt_err("bad output weight"))?;
                self.output_weight[j][i] = v;
                sc.skip_ws();
            }
        }

        Ok(())
    }

    /// Serialize exactly as C `save_net` writes.
    fn save_net_string(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("{} {} {}\n", self.num_inputs, self.num_hidden, self.num_output));
        s.push_str(&format!("{}\n", self.num_training));

        for i in 0..self.num_inputs as usize {
            // An unset (NULL) name is written as an empty line.
            s.push_str(&self.input_name[i]);
            s.push('\n');
        }

        for i in 0..self.num_hidden as usize {
            for j in 0..self.num_inputs as usize + 1 {
                s.push_str(&fmt_c_e12(self.hidden_weight[j][i]));
                s.push('\n');
            }
        }

        for i in 0..self.num_output as usize {
            for j in 0..self.num_hidden as usize + 1 {
                s.push_str(&fmt_c_e12(self.output_weight[j][i]));
                s.push('\n');
            }
        }
        s
    }

    /// C `save_net`.
    pub fn save_net(&self, fname: &Path) -> Result<(), NetError> {
        std::fs::write(fname, self.save_net_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_matches_c() {
        assert_eq!(fmt_c_e12(0.01234567890123), "1.234567890123e-02");
        assert_eq!(fmt_c_e12(1.25), "1.250000000000e+00");
        assert_eq!(fmt_c_e12(-0.0), "-0.000000000000e+00");
        assert_eq!(fmt_c_e12(1e300), "1.000000000000e+300");
        assert_eq!(fmt_c_e12(1.5e-310), "1.500000000000e-310");
    }

    #[test]
    fn load_save_roundtrip_eval_net() {
        let src = Path::new("/Users/dblack/Fun/rftg-training-camp/src/network/rftg.eval.0.2.net");
        let orig = std::fs::read(src).expect("read net");
        let text = std::str::from_utf8(&orig).unwrap();
        let mut it = text.split_ascii_whitespace();
        let input: i32 = it.next().unwrap().parse().unwrap();
        let hidden: i32 = it.next().unwrap().parse().unwrap();
        let output: i32 = it.next().unwrap().parse().unwrap();

        let mut net = Net::default();
        net.make_learner(input, hidden, output);
        net.load_net(src).expect("load net");

        let out = Path::new("/private/tmp/claude-501/s/430756715602/scratchpad/net_roundtrip.net");
        net.save_net(out).expect("save net");
        let saved = std::fs::read(out).expect("read saved");
        assert!(saved == orig, "saved net differs from original");

        // load_net_str and the size check
        let mut net2 = Net::default();
        net2.make_learner(input, hidden, output);
        net2.load_net_str(text).expect("load str");
        assert_eq!(net2.save_net_string().as_bytes(), &orig[..]);
        let mut bad = Net::default();
        bad.make_learner(input + 1, hidden, output);
        assert!(bad.load_net_str(text).is_err());

        net.compute_net();
        let s: f64 = net.win_prob.iter().sum();
        assert!((s - 1.0).abs() < 1e-9);
    }
}
