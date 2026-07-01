use std::io::Take;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, SyncSender};
use std::task::{Context, Poll, Waker};

#[derive(Clone)]
pub struct Spawner {
    pub task_sender: SyncSender<Arc<Task>>,
}
pub struct Task {
    future : Mutex<Pin<Box<dyn Future<Output = ()>+Send + 'static>>>,
    task_sender: SyncSender<Arc<Task>>
}

impl Spawner {
    pub fn spawn(&self, future: impl Future<Output= ()> + Send + 'static) {
        let future = Box::pin(future);
        let task = Arc::new(Task {
            future: Mutex::new(future),
            task_sender: self.task_sender.clone()
        });
        self.task_sender.try_send(task).expect("Too many tasks");

    }
}

impl std::task::Wake for Task {
    fn wake(self: Arc<Self>) {
        self.task_sender.send(self.clone()).expect("executor queue full");
    }
}

pub struct Executor {
   pub  receiver: Receiver<Arc<Task>>
}

impl Executor {
    pub fn run(&self) {
        while let Ok(task) = self.receiver.recv() {
            let mut future = task.future.lock().unwrap();
            let waker = Waker::from(task.clone());
            let mut context = Context::from_waker(&waker);
            if let Poll::Pending = future.as_mut().poll(&mut context) {
                println!("Future is pending");
            } else {
                println!("future has woken up");
            }
        }
    }
}