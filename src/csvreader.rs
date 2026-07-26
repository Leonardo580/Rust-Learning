use std::any::Any;
use rayon::iter::ParallelIterator;
use crate::sample_synthesizer::{Columns, Type};
use csv::Trim::Headers;
use env::args_os;
use std::any::{type_name, TypeId};
use std::collections::VecDeque;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fmt::Debug;
use std::fs::{File, read};
use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::ops::{AddAssign, Index};
use std::slice::Iter;
use std::str::Utf8Error;
use std::sync::Mutex;
use std::thread::{Thread, sleep};
use std::time::Duration;
use rayon::prelude::{IndexedParallelIterator, IntoParallelIterator, ParallelSlice, ParallelSliceMut};
use wide::i32x16;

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
    file: Option<File>,
    delimiter: u8,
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
            delimiter: b';',
            file: None
        }
    }

    fn index(&self, column_name: &str) -> usize {
        self.schema
            .iter()
            .position(|s| s.name == column_name)
            .expect("column doesn't exist")
    }
    pub fn read_large_file(&mut self, path: &str, delimiter: u8, chunk_size: u64)    {
        let  file = File::open(path).expect("cannot open batch file");
        self.file = Some(file);
        self.delimiter = delimiter;
        let Some(file) = &mut self.file else {panic!("Cannot open batch file")};
        let mut tmp_buffer = vec![0u8; 1024*1024];
        file.read(tmp_buffer.as_mut_slice()).expect("cannot read batch file");
        let mut header_len =  0usize;
        let csv = CSVReader::from_buffer(delimiter, &mut tmp_buffer, &mut header_len);
        self.buffer = vec![0;(csv.row_size*chunk_size) as usize];
        self.row_size = csv.row_size;
        self.schema = csv.schema;
        file.seek(SeekFrom::Start(header_len as u64)).unwrap();
        Self::take_by_batch(file, &mut self.buffer, self.delimiter, &mut self.schema);
    }
    fn take_by_batch(file: &mut File, buffer: &mut [u8], delimiter: u8,  columns: &mut Vec<Column>) -> bool {
        let _ = match file.read(buffer) {
            Ok(n) => {
                if n == 0 {
                    return false;
                }
                return true;
            }
            Err(error) => {
                return false;
            }
        };

        // let mut csv = CSVReader::from_buffer(delimiter, buffer);
        // *columns = csv.schema;
        true
    }
    pub fn from(path: &str, delimiter: u8) -> CSVReader {
        let mut buffer = read(path).expect("Failed to open the file");
        Self::from_buffer(delimiter, &mut buffer, &mut 0)
    }

    fn get_row_size(iter: &mut Iter<u8>, delimiter: u8, columns: &mut Vec<Column>, headers: &mut VecDeque<String> ) -> usize {
        let mut row_size=0usize;
        let mut word: Vec<u8> = vec![];
        let mut size = 0_u64;
        let mut size_offset: u64 = 0;

        while let Some(character) = iter.next() {
            row_size += 1;

            word.push(*character);
            size += 1;

            if *character == delimiter || *character == b'\n' {
                let length = word.len();
                let borrowed_word = &mut word[..length];
                if let Ok(_) = lexical::parse::<i32, _>(&borrowed_word) {
                    columns.push(Column {
                        column_type: PlainType::INTEGER,
                        offset: size_offset,
                        width: size-1,
                        name: headers.pop_front().unwrap(),
                    })
                } else {
                    match fast_float::parse::<f32, _>(&borrowed_word) {
                        Ok(_) => columns.push(Column {
                            column_type: PlainType::FLOAT,
                            offset: size_offset,
                            width: size-1,
                            name: headers.pop_front().unwrap(),
                        }),
                        Err(num) => columns.push(Column {
                            column_type: PlainType::STRING,
                            offset: size_offset,
                            width: size-1,
                            name: headers.pop_front().unwrap(),
                        }),
                    }
                }

                size = 0;
                size_offset = row_size as u64;
                word.clear();
            }
            if *character == b'\n' {
                break;
            }
        }
        row_size
    }

    fn from_buffer(delimiter: u8, buffer: &mut [u8],  header_len: &mut usize) -> CSVReader {
        let mut row_size: u64 = 0_u64;
        let mut word: Vec<u8> = vec![];
        let mut size = 0_u64;
        let mut h: Vec<u8> = vec![];
        let mut header: Vec<&u8> = vec![];
        let mut headers: VecDeque<String> = VecDeque::new();
        for character in buffer.iter().take_while(|&&x| x != b'\n') {
            header.push(character);
        }
        header.push(&b';');
        for &character in &header {
            h.push(*character);
            if *character == b';' || *character == *header[header.len() - 1] {
                match str::from_utf8(&h[..h.len()]) {
                    Ok(s) => {
                        headers.push_back(s[..s.len() - 1].to_string());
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
        let iter: &mut Iter<u8> = &mut buffer[header.len()..].iter();
        *header_len = header.len();
        row_size = CSVReader::get_row_size(iter, delimiter, &mut columns, &mut headers) as u64;

        let buffer: Vec<u8> =match buffer.len()< header.len()  {
            true => {Vec::new()}
            false => {buffer[header.len()..].to_vec()}
        };
        let mut iter = buffer.iter();

        CSVReader {
            schema: columns,
            row_size,
            buffer,
            current_line: 0,
            delimiter,
            file: None
        }
    }

    fn get_row<'a>(file: &mut File, buffer: &'a mut [u8], row_size: usize, delimiter: u8,  current_line: &mut usize, schema: &mut Vec<Column>) -> Option<&'a[u8]> {
        let mut current = (*current_line * row_size as usize) as usize;
        if (current + row_size as usize > buffer.len()) {
            if (Self::take_by_batch(file, buffer, delimiter, schema)) {
                current = 0
            } else {
                return None;
            }
        }

         Some(&buffer[current..current + row_size as usize])

    }

    fn get_row_from_buffer<'a>(&self,  current_line: &usize, buffer: &'a [u8]) -> Option<&'a [u8]> {
        let current = (*current_line * self.row_size as usize) as usize;
        if (current + self.row_size as usize > buffer.len()) {
              return None;

        }

        Some(&buffer[current..current + self.row_size as usize])
    }

    pub fn map< F, T>(&mut self, c: F)-> Vec<T> where F: Fn(&Row)-> T {
        let mut result: Vec<T> =  vec![];
        let schema = &mut self.schema;
        let Some(file) = &mut self.file else {panic!("can't map a file")};
        while let Some(line) = Self::get_row(
            file,
            &mut self.buffer,
            self.row_size as usize,
            self.delimiter,
            &mut (self.current_line as usize),
            schema) {
            let row = Row::new(schema, line);
            let row = c(&row);
            result.push(row);
            self.current_line+=1;
        };
        result
    }
    pub fn map_multithreaded< F, T >(&mut self, c: F)-> Vec<T> where F: Fn(&Row)-> T+ Send + Sync, T: Send + Sync{
        let thread_count = rayon::current_num_threads();
        let mut result_chunk: Vec<Mutex<Vec<T>>> = Vec::new();
        for _ in 0..thread_count {
            result_chunk.push(Mutex::new(Vec::new()));
        }
        let mut buffer_start = 0usize;
        let buffer_size = thread_count * self.row_size as usize * 100;
        while buffer_start + buffer_size < self.buffer.len() {
            let slice_of_buffer = &self.buffer[buffer_start..buffer_start+ buffer_size ];
            buffer_start += buffer_size;
            let chunk_size =( (slice_of_buffer.len() / self.row_size as usize) / thread_count)* self.row_size as usize;
            slice_of_buffer.par_chunks(chunk_size)
                .enumerate()
                .for_each(| (index, chunk)| {
                        let mut result_chunk_locked =  result_chunk[index].lock().unwrap();
                        let mut current_line = 0usize;
                        while let Some(line) = self.get_row_from_buffer(&current_line, chunk) {
                            let row = Row::new(&self.schema, line);
                            let row = c(&row);
                           result_chunk_locked.push(row);
                            current_line += 1;
                        };
                });
        }
        let mut current_line = 0usize;
        let mut last_result_chunk = result_chunk[result_chunk.len() - 1].lock().unwrap();
        let slice_of_buffer = &self.buffer[buffer_start..];
        loop {
            if let Some(line) = self.get_row_from_buffer(&current_line, slice_of_buffer) {
                let row = Row::new(&self.schema, line);
                let row = c(&row);
                last_result_chunk.push(row);
                current_line += 1;
            } else {
                break;
            }
        }

       drop(last_result_chunk);
        result_chunk.into_iter()
            .map(|x| {x.into_inner().unwrap()})
            .flatten()
            .collect()

    }

    pub fn save<T>(path: &str, values: T) -> Result<(), Box<dyn Error>> where T: AsRef<[u8]> {
        let mut file = File::create(path)?;
        let bytes = values.as_ref(); 
        match file.write_all(bytes) {
            Ok(_) => {
                Ok(())
            }
            Err(err) => {
                Err(From::from(err)) 
            }
        }
    }


}
pub trait Reduce<T> {
    fn reduce<A, F>(self, init: A, f: F) -> A where F: Fn(A, T) -> A;
}
pub trait ReduceSIMD {
    fn reduce_simd(&self) -> i32;

}
impl<T> Reduce<T> for Vec<T> where T: Debug{
     fn reduce<A, F>(self, init: A, f: F) -> A where F: Fn(A, T) -> A{
        let mut accum = init;
        let mut iter= self.into_iter();
        while let Some(line ) = iter.next() {
            accum = f(accum, line);
        }
        accum
    }


}
impl ReduceSIMD for Vec<i32> {
    fn reduce_simd(&self) -> i32 {
        let mut counter = 0usize;
        let mut result = wide::i32x16::new([0_i32; 16]);
        while counter+16 <= self.len() {
            let s = wide::i32x16::from(&self[counter..counter+16]);
            result.add_assign(s);
            counter+=16;
        }
        let mut iter = self[counter..].iter();
        let mut result_i32 = result.reduce_add();
        while let Some(&v) = iter.next() {
                result_i32 = result_i32.wrapping_add(v);
        };
        result_i32

    }
}