use chrono::Utc;
// use rppal::gpio::Gpio;
// use rppal::i2c::I2c;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::time::{Duration, Instant};
use std::thread;

// ==========================================
// 1. Define the Data Schema
// ==========================================
#[derive(Serialize, Deserialize, Debug)]
struct VibrationData {
    avg_g: f32,
    peak_g: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct TemperatureData {
    current_c: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct AudioData {
    dominant_freq_hz: f32,
    amplitude_db: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct SensorRecord {
    timestamp: String,
    location: String,
    vibration: VibrationData,
    temperature: TemperatureData,
    audio: AudioData,
}

// ==========================================
// 2. Configuration Constants
// ==========================================
// Set the logging duration. (e.g., 60 minutes)
const LOGGING_DURATION_MINUTES: u64 = 60;
// How often to sample the data and write to the file (in milliseconds)
const POLLING_INTERVAL_MS: u64 = 5000; 
const LOG_FILE_PATH: &str = "machinery_dataset.jsonl";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Starting Headless Data Logger on Raspberry Pi Zero W...");
    println!("Logging data to {} for {} minutes.", LOG_FILE_PATH, LOGGING_DURATION_MINUTES);

    // ==========================================
    // 3. Open the File in Append Mode
    // ==========================================
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(LOG_FILE_PATH)?;

    // ==========================================
    // 4. Setup Hardware Sensors (rppal)
    // ==========================================
    // Uncomment and configure when connecting physical pins
    // let mut i2c = I2c::new()?;
    // i2c.set_slave_address(0x53)?; // Example: ADXL345

    let start_time = Instant::now();
    let duration_limit = Duration::from_secs(LOGGING_DURATION_MINUTES * 60);

    // ==========================================
    // 5. Main Logging Loop
    // ==========================================
    while start_time.elapsed() < duration_limit {
        
        // --- Simulated Sensor Reading ---
        // Replace these dummy functions with actual I2C/GPIO read logic.
        let v_peak = read_vibration_peak();
        let t_curr = read_temperature();
        let a_freq = read_audio_frequency();

        // Assemble the record
        let record = SensorRecord {
            timestamp: Utc::now().to_rfc3339(),
            location: "Parivarthana_Machine_1".to_string(),
            vibration: VibrationData {
                avg_g: v_peak * 0.7, // Simulated average
                peak_g: v_peak,
            },
            temperature: TemperatureData {
                current_c: t_curr,
            },
            audio: AudioData {
                dominant_freq_hz: a_freq,
                amplitude_db: 75.0, // Simulated decibel reading
            },
        };

        // Serialize to a single JSON line (JSONL format)
        let json_string = serde_json::to_string(&record)?;
        
        // Write to file and flush to ensure data is saved immediately
        // in case of unexpected power loss from the power bank.
        writeln!(file, "{}", json_string)?;
        file.flush()?;

        println!("Logged reading at {:?}", start_time.elapsed());

        // Wait before taking the next reading
        thread::sleep(Duration::from_millis(POLLING_INTERVAL_MS));
    }

    println!("Target logging duration reached. Shutting down safely.");
    Ok(())
}

// ==========================================
// Dummy functions simulating hardware
// ==========================================
fn read_vibration_peak() -> f32 {
    // Math to read I2C registers from ADXL345 would go here
    1.2 
}

fn read_temperature() -> f32 {
    // Read from an IR temp sensor or thermocouple
    45.5 
}

fn read_audio_frequency() -> f32 {
    // Fast Fourier Transform logic for microphone input
    250.0 
}
