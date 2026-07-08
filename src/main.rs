use crate::sample_synthesizer::{Columns, Synthesizer, Type};
use csv::StringRecord;
use serde::Deserialize;
use std::error::Error;
use std::io::{BufRead, Read};
use std::ops::{Add, Div};
use std::sync::Arc;
use std::time::{Duration, Instant};
use serde::de::Unexpected::Str;
use tokio::fs::File;
use crate::sample_synthesizer::Type::INTEGER;

mod csvreader;
mod sample_synthesizer;
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Record<'a> {
    col1: i32,
    col2: &'a [u8],
    col4: &'a [u8],
    col3: &'a [u8],
    col5: f32,
}

fn run() -> Result<u64, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .has_headers(true)
        .from_path("tmp.csv")?;
    let headers = reader.headers()?.clone();
    let mut record = StringRecord::new();
    let mut negative_numbers = 0_u64;
    while reader.read_record(&mut record)? {
        let r: Record = record.deserialize(Some(&headers))?;
        if r.col1 < 0 || r.col5 < 0_f32 {
            negative_numbers += 1;
        }
    }
    Ok(negative_numbers)
}
#[tokio::main]
async fn main() {
    let start = Instant::now();
    let mut csv = csvreader::CSVReader::from("tmp.csv".into(), b';');
    let finished = Instant::now() - start;
    println!("{:?} in {:?}", csv.schema, finished);
    let start = Instant::now();
    let col0 = csv.map(|row|
        { let bytes = row.field(0).unwrap();
         //    let str_bytes = simdutf8::basic::from_utf8(bytes).unwrap();
         // String::from(str_bytes)
        lexical::parse::<i32,_>(bytes).unwrap()
        });
    let finished = Instant::now() - start;

    println!("col1 {:?} in {:?}", col0,  finished);
}

async fn multithreading(synthesizer: Arc<Synthesizer>) -> Duration {
    let start = Instant::now();
    synthesizer.synthesize_with_threads().await;
    let time = Instant::now() - start;
    time
}
async fn single_thread(synthesizer: Arc<Synthesizer>) -> Duration {
    let start = Instant::now();
    synthesizer.synthesize_with_one_thread().await;
    let time = Instant::now() - start;
    time
}
