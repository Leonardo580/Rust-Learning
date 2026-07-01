use std::sync::mpsc::sync_channel;
use crate::executor::{Executor, Spawner};

mod executor;

fn main() {
    let (sender, receiver) =sync_channel(10_000);
    let executor = Executor {
        receiver
    };
    let spawner = Spawner {
        task_sender: sender,
    };

    spawner.spawn(async {
        println!("my man ");
    });
    drop(spawner);
    executor.run();

}
