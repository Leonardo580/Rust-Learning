use std::ops::{Add, Div};
use std::sync::Arc;
use std::time::{Duration, Instant};
use crate::sample_synthesizer::{Columns, Synthesizer, Type};

mod csvreader;
mod sample_synthesizer;

#[tokio::main]
async fn main() {


    let mut columns:Vec<Columns> = Vec::new();
    columns.push(Columns  {
        name: "Col1".into(),
        value: Type::INTEGER(3)}
    );
    columns.push(Columns  {
        name: "Col2".into(),
        value: Type::STRING("".into())});
    columns.push(Columns  {
        name: "Col2".into(),
        value: Type::STRING("".into())})    ;
    columns.push(Columns  {
        name: "Col2".into(),
        value: Type::STRING("".into())})    ;
    columns.push(Columns  {
        name: "Col2".into(),
        value: Type::FLOAT(2.2.into())});

    let synthsizer = Arc::new(Synthesizer::new(columns, 1000, 1000 ));
    let mut  avg_wth_threads = Duration::new(0,0);
    let mut avg_single_thread = Duration::new(0,0);

    let n = 10;
    for _ in 0..n {


          avg_single_thread +=  tokio::spawn(single_thread(synthsizer.clone())).await.unwrap();
          avg_wth_threads +=  tokio::spawn(multithreading(synthsizer.clone())).await.unwrap();


        // println!("single thread took: {:?}",time);
    }
    println!("Multithreading finished in a average {:?}", avg_wth_threads/n);
    println!("single threaded finished in a average {:?}", avg_single_thread/n);
    println!("multithreading is faster by  {:?}%",  avg_single_thread.div_duration_f32(avg_wth_threads)*100_f32);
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