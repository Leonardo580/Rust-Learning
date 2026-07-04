use env::args_os;
use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs::File;
use std::thread::{sleep};
use std::time::{Duration};

fn get_first_arg() -> Result<OsString, Box<dyn Error>> {
    match args_os().nth(1) {
        None => {
            Err(From::from("expected 1 arg at least "))
        },
        Some(res) => {
            Ok(res)
        }
    }
}

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    let file_path = get_first_arg()?;
    println!("{:?}", file_path);
    sleep(Duration::from_secs(10));
    let file = File::open(file_path)?;
    let mut reader = csv::Reader::from_reader(file);
    for result in reader.records() {
        match result {
            Ok(res) => {
                println!("Alright {:?}", res);

            }
            Err(_) => {
                eprintln!("Houstin we have problem !");
                ()
            }
        }
    }
    Ok(())
}