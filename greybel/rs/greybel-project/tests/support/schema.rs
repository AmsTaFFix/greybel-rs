use typedef_core::RecordKey;

pub fn collect_member_texts<T: TryFrom<u32> + RecordKey>() -> Vec<String> {
    (0..)
        .map_while(|value| T::try_from(value).ok())
        .map(|member| member.as_key().to_owned())
        .collect()
}
