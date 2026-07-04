use crate::sample_synthesizer::Type::{FLOAT, INTEGER, STRING};
use rand::distr::Alphanumeric;
use rand::{ RngExt};
use rayon::iter::ParallelIterator;
use rayon::prelude::*;
use std::error::Error;
use std::io::{ Write};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncWriteExt, BufWriter};
pub enum Type {
    STRING(String),
    INTEGER(i32),
    FLOAT(f32),
}
pub struct Columns {
    pub name: String,
    pub value: Type,
}
pub struct Synthesizer {
    columns: Vec<Columns>,
    lines: u32,
    size: u32,
}

impl Synthesizer {
    pub fn new(columns: Vec<Columns>, lines: u32, size: u32) -> Synthesizer {
        Synthesizer {
            columns,
            lines,
            size,
        }
    }

    fn synthesize_one_row(&self) -> Vec<Columns> {
        let mut result: Vec<Columns> = Vec::new();
        let num_of_non_string = self
            .columns
            .iter()
            .filter(|v| !matches!((**v).value, Type::STRING(_)))
            .count() as u32;

        for key in self.columns.iter() {
            result.push(Columns {
                name: key.name.clone(),
                value: match key.value {
                    Type::STRING(_) => {
                        let mut result = String::new();
                        let mut rng = rand::rng();
                        let size_for_string = self.size - num_of_non_string * 11;
                        let size_for_string =
                            size_for_string / (self.columns.len() as u32 - num_of_non_string);
                        for _ in 00..size_for_string {
                            let c: char = rng.sample(Alphanumeric) as char;
                            result.push(c);
                        }
                        STRING(result)
                    }
                    Type::INTEGER(_) => INTEGER(rand::random::<i32>()),
                    Type::FLOAT(_) => FLOAT(rand::random::<f32>() * rand::random::<i32>() as f32),
                },
            });
        }
        result
    }
    fn pad_number(num: i32) -> String {
        let mut result = String::from("-0000000000");

        if num >= 0 {
            unsafe { result.as_bytes_mut()[0] = b'+' };
        }

        let num_string = num.abs().to_string();
        result.replace_range(result.len() - num_string.len()..result.len(), &num_string);

        result
    }
    fn pad_float(num: f32) -> String {
        if num.is_nan() {
            return String::from("   +NAN_f32 ");
        } else if num.is_infinite() {
            return if num.is_sign_positive() {
                String::from("   +INF_f32 ")
            } else {
                String::from("   -INF_f32 ")
            };
        }

        let raw = format!("{:e}", num);
        let parts: Vec<&str> = raw.split("e").collect();
        let raw_exp = parts[1].parse::<i32>().unwrap();
        let fixed_exp = format!("e{:+03}", raw_exp);
        let sign = if num.is_sign_positive() {"+"} else {"-"};
        let base_num = num.abs();
        let norm_factor = 10.0_f32.powi(raw_exp);
        let mantissa = if norm_factor == 0.0 { 0.0 } else { base_num / norm_factor };
        let fixed_mantissa = format!("{:.4}", mantissa);
        format!("{}{}{}", sign, fixed_mantissa, fixed_exp)
    }
    pub fn get_one_row_bytes(&self) -> Vec<u8> {
        let row: Vec<String> = self
            .synthesize_one_row()
            .iter()
            .map(|x1| match &x1.value {
                STRING(s) => s.clone(),
                INTEGER(s) => Self::pad_number(*s),
                FLOAT(s) => Self::pad_float(*s),
            })
            .collect();
        let row_string = format!("{}\n", row.join(";"));
        row_string.as_bytes().to_vec()
    }
    pub async fn synthesize_with_threads(&self) {
        let header: Vec<&str> = self.columns.iter().map(|x| x.name.as_str()).collect();
        let header_string: String = format!("{}\n", header.join(";"));
        let mut file = tokio::fs::File::create("tmp.csv").await.expect("can't open file");
        let one_row_size = self.get_one_row_bytes().as_slice().len();
        let size = one_row_size as u64 * self.lines as u64;
        file.write_all(header_string.as_bytes()).await
            .expect("Can't even write header");
        let current_num_threads = rayon::current_num_threads() as u32;
        let size = size + size % current_num_threads as u64;
        let chunk_size = size / current_num_threads as u64;
        let remainder_lines =
            ((chunk_size % one_row_size as u64) * current_num_threads as u64) / one_row_size as u64;
        let chunk_size = chunk_size - (chunk_size % one_row_size as u64);
        let buffer_size = (chunk_size * (current_num_threads) as u64) as usize;
        let mut buffer: Vec<u8> = vec![0u8; buffer_size];
        buffer
            .par_chunks_mut(chunk_size as usize)
            .enumerate()
            .for_each(|(_, mut chunk)| {
                loop {
                    let row = self.get_one_row_bytes();
                    if chunk.len() < row.len() {
                        // panic!("Buffer exceeded");
                        break;
                    }
                    if let Err(_) = chunk.write_all(&row) {
                        println!("exceeded buffer!");
                    }
                }
            });
        for _ in 0..remainder_lines {
            let row = self.get_one_row_bytes();
            if let Err(_) = file.write_all(&row).await {
                println!("exceeded buffer!");
            }
        }
        file.write_all(&buffer).await.expect("error writing the file");
        file.flush().await.expect("error writing to disk");

        
    }
    pub async fn synthesize_with_one_thread(&self) {
        let file = tokio::fs::File::create("output_st.csv")
            .await
            .expect("error creating file");
        let mut writer = BufWriter::new(file);
        for j in 00..self.lines {
            let row = self.get_one_row_bytes();

            // let row = format!("{}\n", row.join(";"));
            writer
                .write_all(&row)
                .await
                .expect("couldn't write to file");
        }
        writer.flush().await.expect("couldn't close file");
    }
}
