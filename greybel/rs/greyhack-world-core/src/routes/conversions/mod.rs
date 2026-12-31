mod computer;
mod credential;
mod file_ownership;
mod files;
mod name_kind;
mod network;
mod outcome;
mod refusal;
mod side;

pub trait IntoProtocol {
    type Output;

    fn into_protocol(self) -> Self::Output;
}

pub trait TryProtocolFrom<S>: Sized {
    type Error;

    fn try_from(value: S) -> Result<Self, Self::Error>;
}

impl<T: IntoProtocol, E: IntoProtocol> IntoProtocol for Result<T, E> {
    type Output = Result<T::Output, E::Output>;

    fn into_protocol(self) -> Self::Output {
        self.map(IntoProtocol::into_protocol)
            .map_err(IntoProtocol::into_protocol)
    }
}

impl<T: IntoProtocol> IntoProtocol for Option<T> {
    type Output = Option<T::Output>;

    fn into_protocol(self) -> Self::Output {
        self.map(IntoProtocol::into_protocol)
    }
}

impl<T: IntoProtocol> IntoProtocol for Vec<T> {
    type Output = Vec<T::Output>;

    fn into_protocol(self) -> Self::Output {
        self.into_iter().map(IntoProtocol::into_protocol).collect()
    }
}
