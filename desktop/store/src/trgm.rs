//! "Did you mean": pg_trgm's `similarity` / `%` (threshold 0.3) over the loose keys, as an index in
//! memory (built on first use, about half a second). Gives the web API's list exactly: the top 60
//! key rows by (similarity desc, key), one per key, 8 by (best similarity desc, key).

use rusqlite::Connection;
use std::collections::HashMap;

#[derive(Default)]
pub struct Index {
  /// per distinct loose key: its trigram count, and its (key_slp1, rows) sorted by key
  ntr: Vec<u16>,
  slp: Vec<Vec<(String, u32)>>,
  post: HashMap<u32, Vec<u32>>,
}

fn trgms(s: &str) -> Vec<u32> {
  let mut out = Vec::new();
  for w in s
    .split(|c: char| !c.is_ascii_alphanumeric())
    .filter(|w| !w.is_empty())
  {
    let mut b = vec![b' ', b' '];
    b.extend(w.to_ascii_lowercase().bytes());
    b.push(b' ');
    for win in b.windows(3) {
      out.push(u32::from_le_bytes([win[0], win[1], win[2], 0]));
    }
  }
  out.sort_unstable();
  out.dedup();
  out
}

impl Index {
  pub fn build(c: &Connection) -> rusqlite::Result<Index> {
    let mut st = c.prepare(
      "SELECT key_loose, key_slp1, count(*) FROM entry_keys GROUP BY key_loose, key_slp1 ORDER BY key_loose, key_slp1",
    )?;
    let mut rows = st.query([])?;
    let mut ix = Index::default();
    let mut last = String::new();
    while let Some(r) = rows.next()? {
      let loose: String = r.get(0)?;
      if loose != last || ix.slp.is_empty() {
        let t = trgms(&loose);
        let i = ix.slp.len() as u32;
        ix.ntr.push(t.len() as u16);
        for x in t {
          ix.post.entry(x).or_default().push(i);
        }
        ix.slp.push(Vec::new());
        last = loose;
      }
      ix.slp
        .last_mut()
        .unwrap()
        .push((r.get(1)?, r.get::<_, i64>(2)? as u32));
    }
    ix.post.values_mut().for_each(|v| v.shrink_to_fit());
    Ok(ix)
  }

  pub fn similar(&self, q: &str) -> Vec<String> {
    let tq = trgms(q);
    let mut counts: HashMap<u32, u16> = HashMap::new();
    for t in &tq {
      for &k in self.post.get(t).into_iter().flatten() {
        *counts.entry(k).or_default() += 1;
      }
    }
    let mut rows: Vec<(f32, &str, u32)> = Vec::new();
    for (k, c) in counts {
      let c = c as f32;
      let sim = c / (self.ntr[k as usize] as f32 + tq.len() as f32 - c);
      if sim as f64 >= 0.3 {
        rows.extend(
          self.slp[k as usize]
            .iter()
            .map(|(s, n)| (sim, s.as_str(), *n)),
        );
      }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
    let mut best: Vec<(f32, &str)> = Vec::new();
    let mut taken = 0u32;
    for (s, k, n) in rows {
      if taken >= 60 {
        break;
      }
      taken += n;
      match best.iter_mut().find(|b| b.1 == k) {
        Some(b) => b.0 = b.0.max(s),
        None => best.push((s, k)),
      }
    }
    best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
    best
      .into_iter()
      .take(8)
      .map(|(_, k)| k.to_string())
      .collect()
  }
}
