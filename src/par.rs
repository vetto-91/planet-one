//! Lavori pesanti di generazione su tutti i core con `rayon` (ADR 0056 / OneEngine).
//!
//! Divide il lavoro in pezzi indipendenti su thread pool work-stealing: i risultati tornano
//! nell'ordine deterministico degli indici, identico al calcolo in serie.

use rayon::prelude::*;

/// `f(i)` per `i` in `0..n`, in parallelo, con i risultati nell'ordine di `i`.
pub fn map<T, F>(n: usize, f: F) -> Vec<T>
where
    T: Send + 'static,
    F: Fn(usize) -> T + Sync,
{
    if n <= 1 {
        return (0..n).map(f).collect();
    }
    (0..n).into_par_iter().map(&f).collect()
}

/// `(0..len).map(f).collect()` calcolato a blocchi su tutti i core, stesso ordine e stessi valori.
pub fn collect<T, F>(len: usize, f: F) -> Vec<T>
where
    T: Send + 'static,
    F: Fn(usize) -> T + Sync,
{
    let threads = rayon::current_num_threads().max(1);
    if len < 4096 || threads == 1 {
        return (0..len).map(f).collect();
    }
    (0..len)
        .into_par_iter()
        .with_min_len(len.div_ceil(threads * 4).max(256))
        .map(&f)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_matches_serial_order_and_values() {
        let f = |i: usize| (i as f32 * 0.37).sin() * i as f32;
        for len in [0, 1, 7, 4095, 4096, 100_003] {
            let serial: Vec<f32> = (0..len).map(f).collect();
            assert_eq!(collect(len, f), serial, "len {len}");
        }
    }

    #[test]
    fn map_keeps_order() {
        assert_eq!(
            map(10, |i| i * i),
            (0..10).map(|i| i * i).collect::<Vec<_>>()
        );
    }
}
