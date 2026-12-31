use std::future::ready;

use greybel_interpreter::{InputFuture, Key, Stdin};
use greybel_test_support::future::block_on;
use greyhack_world::{PlayerOptions, World};

use super::{change_router, find_player_router};

pub struct PollStdin;

impl Stdin for PollStdin {
    fn read_line(&self, _prompt: &str, _echo: greybel_interpreter::Echo) -> InputFuture<String> {
        Box::pin(ready(Ok(String::new())))
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        Box::pin(ready(Ok(Key::Char('a'))))
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        Box::pin(ready(Ok(Some(Key::Char('a')))))
    }
}

pub struct KeySequenceStdin {
    pub keys: std::cell::RefCell<std::collections::VecDeque<Key>>,
}

impl Stdin for KeySequenceStdin {
    fn read_line(&self, _prompt: &str, _echo: greybel_interpreter::Echo) -> InputFuture<String> {
        Box::pin(ready(Ok(String::new())))
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        Box::pin(ready(Ok(Key::Enter)))
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        Box::pin(ready(Ok(self.keys.borrow_mut().pop_front())))
    }
}

pub fn create_world_with_player_router_at_origin() -> World {
    let mut world = block_on(World::new(&PlayerOptions::default())).expect("a world");
    let source = find_player_router(&world);

    change_router(&mut world, source, |router| router.map = [0.0, 0.0]);

    world
}
