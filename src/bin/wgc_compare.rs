//! Reads UTC calendar strings (one per line) from stdin and prints
//! `utc,et` using this crate.
//!
//! Used by `tools/wgc2_compare.py`.

use std::io::{self, BufRead};
use std::process;

use stkcraft_time::convert::utc_to_et;
use stkcraft_time::{Calendar, LeapSecondTable};

mod common;
use common::parse_utc;

fn main() {
    let lsk = LeapSecondTable::builtin().expect("bundled naif0012.tls");

    for line in io::stdin().lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                eprintln!("stdin error: {error}");
                process::exit(1);
            }
        };

        let value = line.trim();
        if value.is_empty() {
            continue;
        }

        let dt = match parse_utc(value) {
            Some(dt) => dt,
            None => {
                eprintln!("invalid UTC string: {value}");
                process::exit(1);
            }
        };

        match utc_to_et(&dt, Calendar::Gregorian, &lsk) {
            Ok(et) => println!("{value},{et:.12}"),
            Err(error) => {
                eprintln!("conversion error for {value}: {error}");
                process::exit(1);
            }
        }
    }
}
