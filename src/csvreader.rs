use crate::sample_synthesizer::{Columns, Type};
use csv::Trim::Headers;
use env::args_os;
use std::collections::VecDeque;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{File, read};
use std::io::{BufRead, Read, Write};
use std::ops::Index;
use std::str::Utf8Error;
use std::thread::{Thread, sleep};
use std::time::Duration;

pub const INTEGER_SIZE: u8 = 6_u8;
pub const FLOAT_SIZE: u8 = 6_u8;
#[derive(Debug)]

enum PlainType {
    INTEGER,
    FLOAT,
    STRING,
}
#[derive(Debug)]
pub struct Column {
    column_type: PlainType,
    name: String,
    offset: u64,
    width: u64,
}
#[derive(Debug)]
pub struct CSVReader {
    row_size: u64,
    pub schema: Vec<Column>,
    buffer: Vec<u8>,
    current_line: u64,
}
#[derive(Debug)]
pub struct Row<'a> {
    slice: &'a [u8],
    schema: &'a [Column],
}
impl Row<'_> {
    pub fn new<'a>(schema: &'a [Column], slice: &'a [u8]) -> Row<'a> {
        Row { schema, slice }
    }

    pub fn field(&self, index: usize) -> Result<&[u8], Box<dyn Error>> {
        if (self.schema.len() > index) {
            let column = &self.schema[index];
            let till = column.offset + column.width-1;
            return Ok(&self.slice[column.offset as usize..till as usize]);
        }
        Err("Index outside of bound".into())
    }
}
impl CSVReader {
    pub fn new() -> CSVReader {
        CSVReader {
            row_size: 0,
            schema: vec![],
            buffer: vec![],
            current_line: 0,
        }
    }

    fn index(&self, column_name: &str) -> usize {
        self.schema
            .iter()
            .position(|s| s.name == column_name)
            .expect("column doesn't exist")
    }

    pub fn from(path: &str, delimiter: u8) -> CSVReader {
        let mut buffer = read(path).expect("Failed to open the file");
        let mut row_size: u64 = 0_u64;
        let mut word: Vec<u8> = vec![];
        let mut size = 0_u64;
        let mut h: Vec<u8> = vec![];
        let mut header: Vec<&u8> = vec![];
        let mut headers: VecDeque<String> = VecDeque::new();
        for character in buffer.iter().take_while(|&&x| x != b'\n') {
            header.push(character);
        }
        header.push(&b';' );
        for &character in &header {
            h.push(*character);
            if *character == b';' || *character == *header[header.len() - 1] {
                match str::from_utf8(&h[..h.len()]) {
                    Ok(s) => {
                        headers.push_back(s[..s.len()-1].to_string());
                        h.clear();
                    }
                    Err(_) => {
                        eprintln!("can't decode utf8 character")
                    }
                };
            }

        }
        let mut columns: Vec<Column> = vec![];
        let mut size_offset: u64 = 0;
        let buffer: Vec<u8> = buffer[header.len()..].to_vec(); 
        let mut iter = buffer.iter();
        println!("{:?}", headers);
        while let Some(character) = iter.next() {
            row_size += 1;

            word.push(*character);
            size += 1;

            if *character == delimiter || *character == b'\n' {
                let length = word.len();
                let borrowed_word = &mut word[..length - 1];
                if let Ok(_) = lexical::parse::<i32, _>(&borrowed_word) {
                    columns.push(Column {
                        column_type: PlainType::INTEGER,
                        offset: size_offset,
                        width: size,
                        name: headers.pop_front().unwrap(),
                    })
                } else {
                    match fast_float::parse::<f32, _>(&borrowed_word) {
                        Ok(_) => columns.push(Column {
                            column_type: PlainType::FLOAT,
                            offset: size_offset,
                            width: size,
                            name: headers.pop_front().unwrap(),
                        }),
                        Err(num) => columns.push(Column {
                            column_type: PlainType::STRING,
                            offset: size_offset,
                            width: size,
                            name: headers.pop_front().unwrap(),
                        }),
                    }
                }

                size = 0;
                size_offset = row_size;
                word.clear();
            }
            if *character == b'\n' {
                break;
            }
        }
        CSVReader {
            schema: columns,
            row_size,
            buffer,
            current_line: 0,
        }
    }
    fn get_row(&self,  current_line: usize) -> Option<&[u8]> {
        let current = (current_line * self.row_size as usize) as usize;
        if (current + self.row_size as usize > self.buffer.len()) {
            return None;
        }

         Some(&self.buffer.as_slice()[current..current + self.row_size as usize])

    }

    pub fn map< F, T>(&mut self, c: F)-> Vec<T> where F: Fn(&Row)-> T {
        let mut result: Vec<T> =  vec![];
        while let Some(line) = self.get_row(self.current_line as usize) {
            let row = Row::new(&self.schema, line);
            let row = c(&row);
            result.push(row);
            self.current_line+=1;
        };
        result
    }
}
