//! Reads the EDF+ layout of the B1 files and rejects every other (D79).

use std::str::FromStr;

const ANNOTATIONS: &str = "EDF Annotations";

/// The EEG channels of one file.
#[derive(Debug)]
pub struct Recording {
    /// Samples per second.
    pub rate: usize,
    pub channels: Vec<Channel>,
}

#[derive(Debug)]
pub struct Channel {
    pub label: String,
    /// In microvolts.
    pub samples: Vec<f64>,
}

/// Parses the bytes of an EDF+ file, leaving out its annotation signal.
pub fn parse(bytes: &[u8]) -> Result<Recording, String> {
    if bytes.len() < 256 {
        return Err(format!(
            "file is {} bytes, shorter than the header",
            bytes.len()
        ));
    }
    let count: usize = number(&bytes[252..256], "number of signals")?;
    let header_len: usize = number(&bytes[184..192], "header bytes")?;
    if header_len != 256 * (count + 1) {
        return Err(format!(
            "header bytes is {header_len}, which does not fit {count} signals"
        ));
    }
    let Some((header, data)) = bytes.split_at_checked(header_len) else {
        return Err(format!(
            "file is {} bytes, shorter than the header",
            bytes.len()
        ));
    };
    if !header.is_ascii() {
        return Err("header is not ASCII".into());
    }
    if !header[192..236].starts_with(b"EDF+C") {
        return Err("file is not EDF+C".into());
    }
    let records: usize = number(&header[236..244], "number of records")?;
    let duration: usize = number(&header[244..252], "record duration")?;
    if duration != 1 {
        return Err(format!("record duration is {duration} s, expected 1"));
    }

    // Each field is stored for all signals before the next field, so `offset`
    // is the summed width of the fields before this one.
    let field = |signal: usize, offset: usize, width: usize| {
        let start = 256 + count * offset + signal * width;
        &header[start..start + width]
    };
    let mut labels = Vec::new();
    let mut lengths = Vec::new();
    for signal in 0..count {
        let label = String::from_utf8_lossy(field(signal, 0, 16));
        labels.push(label.trim_end_matches(['.', ' ']).to_owned());
        let length: usize = number(field(signal, 216, 8), "samples per record")?;
        lengths.push(length);
    }
    let annotations = labels.iter().filter(|label| *label == ANNOTATIONS).count();
    if annotations != 1 {
        return Err(format!(
            "file has {annotations} {ANNOTATIONS} signals, expected 1"
        ));
    }
    let rate = labels
        .iter()
        .zip(&lengths)
        .find(|(label, _)| *label != ANNOTATIONS)
        .map_or(0, |(_, length)| *length);
    if rate == 0 {
        return Err("file has no EEG samples".into());
    }
    let record_len = 2 * lengths.iter().sum::<usize>();
    if records.checked_mul(record_len) != Some(data.len()) {
        return Err(format!(
            "data is {} bytes, expected {records} records of {record_len} bytes",
            data.len()
        ));
    }

    let mut channels = Vec::new();
    let mut end = 0;
    for (signal, (label, length)) in labels.into_iter().zip(lengths).enumerate() {
        let start = end;
        end += 2 * length;
        if label == ANNOTATIONS {
            continue;
        }
        if length != rate {
            return Err(format!(
                "{label} has {length} samples per record, expected {rate}"
            ));
        }
        if field(signal, 96, 8).trim_ascii() != b"uV" {
            return Err(format!("{label} is not in uV"));
        }
        let physical_min = f64::from(number::<i32>(field(signal, 104, 8), "physical min")?);
        let physical_max = f64::from(number::<i32>(field(signal, 112, 8), "physical max")?);
        let digital_min = f64::from(number::<i32>(field(signal, 120, 8), "digital min")?);
        let digital_max = f64::from(number::<i32>(field(signal, 128, 8), "digital max")?);
        if digital_max == digital_min {
            return Err(format!("{label} has digital max equal to digital min"));
        }
        let samples = data
            .chunks_exact(record_len)
            .flat_map(|record| record[start..end].as_chunks::<2>().0)
            .map(|sample| {
                let digital = f64::from(i16::from_le_bytes(*sample));
                (digital - digital_min) * (physical_max - physical_min)
                    / (digital_max - digital_min)
                    + physical_min
            })
            .collect();
        channels.push(Channel { label, samples });
    }
    Ok(Recording { rate, channels })
}

fn number<T: FromStr>(field: &[u8], name: &str) -> Result<T, String> {
    let text = String::from_utf8_lossy(field);
    let text = text.trim();
    text.parse()
        .map_err(|_| format!("{name} is not a whole number: {text:?}"))
}

#[cfg(test)]
mod tests {
    use super::parse;

    const RECORD_0: [i16; 5] = [1, -300, 20, -10, 0];
    const RECORD_1: [i16; 5] = [258, 5, 20, 10, 3];

    /// The offset of a signal header field in a file of 3 signals.
    fn at(signal: usize, offset: usize, width: usize) -> usize {
        256 + 3 * offset + signal * width
    }

    fn put(file: &mut [u8], offset: usize, text: &str) {
        file[offset..offset + text.len()].copy_from_slice(text.as_bytes());
    }

    /// Two records of two EEG signals of 2 samples, with an annotation signal
    /// of 1 sample between them.
    fn valid() -> Vec<u8> {
        let mut file = vec![b' '; 1024];
        put(&mut file, 0, "0");
        put(&mut file, 184, "1024");
        put(&mut file, 192, "EDF+C");
        put(&mut file, 236, "2");
        put(&mut file, 244, "1");
        put(&mut file, 252, "3");
        for (signal, label, unit, ranges, length) in [
            (0, "Fcz.", "uV", ["-8092", "8092", "-8092", "8092"], "2"),
            (
                1,
                "EDF Annotations",
                "-",
                ["-32768", "32767", "-32768", "32767"],
                "1",
            ),
            (2, "O1..", "uV", ["100", "300", "-10", "10"], "2"),
        ] {
            put(&mut file, at(signal, 0, 16), label);
            put(&mut file, at(signal, 96, 8), unit);
            for (offset, text) in [104, 112, 120, 128].into_iter().zip(ranges) {
                put(&mut file, at(signal, offset, 8), text);
            }
            put(&mut file, at(signal, 216, 8), length);
        }
        for sample in RECORD_0.into_iter().chain(RECORD_1) {
            file.extend(sample.to_le_bytes());
        }
        file
    }

    /// The error for a valid file with `text` written at `offset`.
    fn error(offset: usize, text: &str) -> String {
        let mut file = valid();
        put(&mut file, offset, text);
        parse(&file).unwrap_err()
    }

    #[test]
    fn valid_file_gives_labels_rate_and_samples() {
        let recording = parse(&valid()).unwrap();
        assert_eq!(recording.rate, 2);
        let [first, second] = &recording.channels[..] else {
            panic!("{:?}", recording.channels);
        };
        assert_eq!(first.label, "Fcz");
        assert_eq!(first.samples, [1.0, -300.0, 258.0, 5.0]);
        assert_eq!(second.label, "O1");
        assert_eq!(second.samples, [100.0, 200.0, 300.0, 230.0]);
    }

    #[test]
    fn file_shorter_than_the_fixed_header_is_an_error() {
        assert_eq!(
            parse(&valid()[..255]).unwrap_err(),
            "file is 255 bytes, shorter than the header"
        );
    }

    #[test]
    fn file_shorter_than_the_signal_header_is_an_error() {
        assert_eq!(
            parse(&valid()[..1023]).unwrap_err(),
            "file is 1023 bytes, shorter than the header"
        );
    }

    #[test]
    fn field_that_is_not_a_number_is_an_error() {
        for (offset, name) in [
            (252, "number of signals"),
            (184, "header bytes"),
            (236, "number of records"),
            (244, "record duration"),
            (at(0, 216, 8), "samples per record"),
            (at(0, 104, 8), "physical min"),
            (at(0, 112, 8), "physical max"),
            (at(0, 120, 8), "digital min"),
            (at(0, 128, 8), "digital max"),
        ] {
            let found = error(offset, "x");
            assert!(
                found.starts_with(&format!("{name} is not a whole number: \"x")),
                "{found}"
            );
        }
    }

    #[test]
    fn header_bytes_that_do_not_fit_the_signals_are_an_error() {
        assert_eq!(
            error(184, "1280"),
            "header bytes is 1280, which does not fit 3 signals"
        );
    }

    #[test]
    fn header_that_is_not_ascii_is_an_error() {
        assert_eq!(error(at(0, 0, 16), "\u{b5}"), "header is not ASCII");
    }

    #[test]
    fn discontinuous_file_is_an_error() {
        assert_eq!(error(192, "EDF+D"), "file is not EDF+C");
    }

    #[test]
    fn record_duration_other_than_one_is_an_error() {
        assert_eq!(error(244, "2"), "record duration is 2 s, expected 1");
    }

    #[test]
    fn missing_or_second_annotation_signal_is_an_error() {
        assert_eq!(
            error(at(1, 0, 16), "Cz..           "),
            "file has 0 EDF Annotations signals, expected 1"
        );
        assert_eq!(
            error(at(0, 0, 16), "EDF Annotations"),
            "file has 2 EDF Annotations signals, expected 1"
        );
    }

    #[test]
    fn no_eeg_samples_is_an_error() {
        assert_eq!(error(at(0, 216, 8), "0"), "file has no EEG samples");
    }

    #[test]
    fn eeg_signals_of_different_lengths_are_an_error() {
        let mut file = valid();
        put(&mut file, at(2, 216, 8), "3");
        file.extend([0; 4]);
        assert_eq!(
            parse(&file).unwrap_err(),
            "O1 has 3 samples per record, expected 2"
        );
    }

    #[test]
    fn unit_other_than_microvolts_is_an_error() {
        assert_eq!(error(at(2, 96, 8), "mV"), "O1 is not in uV");
    }

    #[test]
    fn equal_digital_limits_are_an_error() {
        assert_eq!(
            error(at(2, 128, 8), "-10"),
            "O1 has digital max equal to digital min"
        );
    }

    #[test]
    fn wrong_file_size_is_an_error() {
        let file = valid();
        assert_eq!(
            parse(&file[..file.len() - 1]).unwrap_err(),
            "data is 19 bytes, expected 2 records of 10 bytes"
        );
        assert_eq!(
            error(236, "1"),
            "data is 20 bytes, expected 1 records of 10 bytes"
        );
    }
}
