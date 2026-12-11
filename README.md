# Nasion

A reference bench for brain signal software. Nasion runs an EEG analysis tool on open recordings, runs the same analysis on control inputs, and writes both results into one signed record that anyone can re-run.

Nasion is a research tool for testing EEG analysis software. It is not intended to diagnose or treat any condition, and every claim states its measured accuracy, data and date.

Status: not released. The `site/` folder holds a preview page.

## Data

Download the recordings into a folder named `data`, about 280 MB, then check them:

```bash
printf '%s\n' S{001..109} | xargs -P 4 -I{} curl -fsSL --retry 5 --create-dirs -o 'data/{}/{}R0#1.edf' 'https://physionet.org/files/eegmmidb/1.0.0/{}/{}R0[1-2].edf'
nasion check-data data
```

The recordings are from the [EEG Motor Movement/Imagery Dataset](https://physionet.org/content/eegmmidb/1.0.0/) on PhysioNet, under the [Open Data Commons Attribution License v1.0](https://opendatacommons.org/licenses/by/1-0/).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
