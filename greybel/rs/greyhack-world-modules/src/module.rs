use crate::Registry;

pub trait Module: 'static {
    const NAME: &'static str;

    fn register(registry: &std::rc::Rc<Registry>) -> Self;
}
