use crate::accounts::domain::Profile;
pub(crate) fn profile(seed: &str, organization: bool) -> Profile {
    let hash = seed.bytes().fold(0u64, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u64::from(b))
    });
    let mut digits: Vec<u32> = format!("{:09}", hash % 999_999_999)
        .bytes()
        .map(|b| u32::from(b - b'0'))
        .collect();
    if organization {
        digits.extend([0, 0, 1]);
    }
    for weights in if organization {
        vec![
            vec![5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2],
            vec![6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2],
        ]
    } else {
        vec![
            vec![10, 9, 8, 7, 6, 5, 4, 3, 2],
            vec![11, 10, 9, 8, 7, 6, 5, 4, 3, 2],
        ]
    } {
        let rest = digits.iter().zip(weights).map(|(a, b)| a * b).sum::<u32>() % 11;
        digits.push(if rest < 2 { 0 } else { 11 - rest });
    }
    Profile {
        name: "Test Person".into(),
        document: digits
            .into_iter()
            .map(|d| char::from(b'0' + d as u8))
            .collect(),
        phone: "11987654321".into(),
        responsible: "Test Person".into(),
        country: "Brasil".into(),
        postal_code: "01001000".into(),
        street: "Rua das Flores".into(),
        number: "10".into(),
        district: "Centro".into(),
        city: "São Paulo".into(),
        region: "SP".into(),
        ..Default::default()
    }
}
