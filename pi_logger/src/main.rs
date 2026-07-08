use chrono::Utc;
use rppal::gpio::Gpio;
use simple_dht11::dht11::Dht11;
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
    is_vibrating: bool,
}

#[derive(Serialize, Deserialize, Debug)]
struct TemperatureData {
    current_c: f32,
    humidity_percent: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct AudioData {
    is_loud: bool,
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

// GPIO Pins (BCM numbering)
const VIBRATION_PIN: u8 = 17;
const AUDIO_PIN: u8 = 27;
const DHT11_PIN: u8 = 22;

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
    let gpio = Gpio::new()?;
    let vibration_sensor = gpio.get(VIBRATION_PIN)?.into_input();
    let audio_sensor = gpio.get(AUDIO_PIN)?.into_input();
    let mut dht11 = Dht11::new(DHT11_PIN);

    let start_time = Instant::now();
    let duration_limit = Duration::from_secs(LOGGING_DURATION_MINUTES * 60);

    // ==========================================
    // 5. Main Logging Loop
    // ==========================================
    while start_time.elapsed() < duration_limit {
        
        let is_vibrating = vibration_sensor.is_high(); // Adjust logic if sensor is active low
        let is_loud = audio_sensor.is_high(); // Adjust logic if sensor is active low

        let mut t_curr = 0.0;
        let mut h_curr = 0.0;
        
        // simple-dht11 handles retries internally and returns the successful reading
        let reading = dht11.get_reading();
        t_curr = reading.temperature;
        h_curr = reading.humidity;

        // Assemble the record
        let record = SensorRecord {
            timestamp: Utc::now().to_rfc3339(),
            location: "Parivarthana_Machine_1".to_string(),
            vibration: VibrationData {
                is_vibrating,
            },
            temperature: TemperatureData {
                current_c: t_curr,
                humidity_percent: h_curr,
            },
            audio: AudioData {
                is_loud,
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
