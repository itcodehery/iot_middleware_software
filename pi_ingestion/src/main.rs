use chrono::Utc;
use rppal::gpio::Gpio;
use rppal::i2c::I2c;
use rumqttc::{AsyncClient, MqttOptions, QoS};
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::Duration;
use tokio::time;

// ==========================================
// 1. Serde Payloads
// ==========================================
#[derive(Serialize, Deserialize, Debug)]
struct VibrationData {
    x_g: f32,
    y_g: f32,
    z_g: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct TemperatureData {
    current_c: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct ObstacleData {
    obstacle_detected: bool,
}

#[derive(Serialize, Deserialize, Debug)]
struct SensorPayload {
    timestamp: String,
    location: String,
    sensors: SensorReadings,
}

#[derive(Serialize, Deserialize, Debug)]
struct SensorReadings {
    vibration: VibrationData,
    temperature: TemperatureData,
    obstacle: ObstacleData,
}

// ==========================================
// 2. Hardware Constants
// ==========================================
const MQTT_BROKER_IP: &str = "192.168.1.100";
const MQTT_PORT: u16 = 1883;
const TOPIC: &str = "parivarthana/telemetry/machine_1";

const IR_PIN: u8 = 11;

// ADXL345 I2C Registers
const ADXL345_ADDR: u16 = 0x53;
const POWER_CTL: u8 = 0x2D;
const DATAX0: u8 = 0x32;
// Standard scaling factor for +/- 2g range (3.9 mg/LSB)
const ADXL345_SCALE: f32 = 0.0039;

// ==========================================
// 3. Helper: Read DS18B20 from sysfs
// ==========================================
fn read_ds18b20() -> Option<f32> {
    let w1_dir = "/sys/bus/w1/devices/";

    // Scan for the device directory starting with "28-"
    if let Ok(entries) = fs::read_dir(w1_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("28-") {
                let path = entry.path().join("w1_slave");

                if let Ok(contents) = fs::read_to_string(path) {
                    // 1-Wire returns "YES" if the CRC check passes
                    if contents.contains("YES") {
                        if let Some(t_idx) = contents.find("t=") {
                            let t_str = &contents[t_idx + 2..];
                            if let Ok(raw_temp) = t_str.trim().parse::<f32>() {
                                return Some(raw_temp / 1000.0);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Starting Rust Ingestion Node on Raspberry Pi Zero W...");

    // ==========================================
    // 4. Setup MQTT Client
    // ==========================================
    let mut mqttoptions = MqttOptions::new("pi_zero_node_1", MQTT_BROKER_IP, MQTT_PORT);
    mqttoptions.set_keep_alive(Duration::from_secs(5));

    let (client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

    tokio::spawn(async move {
        loop {
            if let Err(e) = eventloop.poll().await {
                eprintln!("MQTT Connection Error: {:?}", e);
                time::sleep(Duration::from_secs(3)).await;
            }
        }
    });

    // ==========================================
    // 5. Setup Hardware Sensors
    // ==========================================

    // Digital IR Sensor setup
    let gpio = Gpio::new()?;
    let ir_sensor = gpio.get(IR_PIN)?.into_input();

    // I2C ADXL345 setup
    let mut i2c = I2c::new()?;
    i2c.set_slave_address(ADXL345_ADDR)?;
    // Write 0x08 to POWER_CTL register to wake up the sensor into Measure Mode
    i2c.smbus_write_byte(POWER_CTL, 0x08)?;

    println!("Hardware initialized. Starting 5-second telemetry loop...");
    let mut interval = time::interval(Duration::from_secs(5));

    // ==========================================
    // 6. Main Telemetry Loop
    // ==========================================
    loop {
        interval.tick().await;

        // --- Read I2C Vibration ---
        let mut buf = [0u8; 6];
        let (x_g, y_g, z_g) = match i2c.block_read(DATAX0, &mut buf) {
            Ok(_) => {
                // ADXL345 outputs 16-bit, two's complement, little-endian values
                let x_raw = i16::from_le_bytes([buf[0], buf[1]]);
                let y_raw = i16::from_le_bytes([buf[2], buf[3]]);
                let z_raw = i16::from_le_bytes([buf[4], buf[5]]);

                (
                    x_raw as f32 * ADXL345_SCALE,
                    y_raw as f32 * ADXL345_SCALE,
                    z_raw as f32 * ADXL345_SCALE,
                )
            }
            Err(e) => {
                eprintln!("I2C Read Error: {:?}", e);
                (0.0, 0.0, 0.0)
            }
        };

        // --- Read 1-Wire Temperature ---
        let t_curr = read_ds18b20().unwrap_or(-99.0); // Fallback if sysfs read fails

        // --- Read Digital Obstacle ---
        // Many IR modules pull LOW when an obstacle is detected
        let obstacle_detected = ir_sensor.is_low();

        // --- Package and Send ---
        let payload = SensorPayload {
            timestamp: Utc::now().to_rfc3339(),
            location: "Parivarthana Waste Management - Shredder B".to_string(),
            sensors: SensorReadings {
                vibration: VibrationData { x_g, y_g, z_g },
                temperature: TemperatureData { current_c: t_curr },
                obstacle: ObstacleData { obstacle_detected },
            },
        };

        match serde_json::to_string(&payload) {
            Ok(json_string) => {
                println!("Publishing telemetry: {}", json_string);
                if let Err(e) = client
                    .publish(TOPIC, QoS::AtLeastOnce, false, json_string)
                    .await
                {
                    eprintln!("Failed to publish MQTT message: {:?}", e);
                }
            }
            Err(e) => eprintln!("JSON Serialization error: {:?}", e),
        }
    }
}
