use chrono::Utc;
use rppal::gpio::Gpio;
use rppal::i2c::I2c;
use rumqttc::{AsyncClient, MqttOptions, QoS};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time;

// ==========================================
// 1. Define the JSON Schema using Serde
// ==========================================
#[derive(Serialize, Deserialize, Debug)]
struct VibrationData {
    avg_g: f32,
    peak_g: f32,
    status: String,
}

#[derive(Serialize, Deserialize, Debug)]
struct TemperatureData {
    current_c: f32,
    gradient_per_min: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct AudioData {
    dominant_freq_hz: f32,
    amplitude_db: f32,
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
    audio: AudioData,
}

// ==========================================
// 2. Hardware Configuration Constants
// ==========================================
// TODO: Replace with the actual IP address of your laptop running the MQTT Broker & LLaMA-3
const MQTT_BROKER_IP: &str = "192.168.1.100";
const MQTT_PORT: u16 = 1883;
const TOPIC: &str = "parivarthana/telemetry/machine_1";

// Example baselines for anomaly detection at the edge
const VIBRATION_THRESHOLD_G: f32 = 2.0;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Starting Rust Ingestion Node on Raspberry Pi Zero W...");

    // ==========================================
    // 3. Setup MQTT Client
    // ==========================================
    let mut mqttoptions = MqttOptions::new("pi_zero_node_1", MQTT_BROKER_IP, MQTT_PORT);
    mqttoptions.set_keep_alive(Duration::from_secs(5));

    let (client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

    // Spawn a background task to handle MQTT connection events
    tokio::spawn(async move {
        loop {
            if let Err(e) = eventloop.poll().await {
                eprintln!("MQTT Connection Error: {:?}", e);
                time::sleep(Duration::from_secs(3)).await;
            }
        }
    });

    // ==========================================
    // 4. Setup Hardware Sensors (rppal)
    // ==========================================
    // Example: Initialize GPIO for a basic digital sensor (e.g., Infrared obstacle)
    // let gpio = Gpio::new()?;
    // let mut ir_sensor = gpio.get(23)?.into_input(); // Assuming GPIO 23

    // Example: Initialize I2C for a complex sensor (e.g., ADXL345 accelerometer or Temp sensor)
    // let mut i2c = I2c::new()?;
    // i2c.set_slave_address(0x53)?; // Standard I2C address for ADXL345

    println!("Hardware initialized. Starting 5-second telemetry loop...");

    let mut interval = time::interval(Duration::from_secs(5));

    // ==========================================
    // 5. Main Ingestion & Aggregation Loop
    // ==========================================
    loop {
        interval.tick().await;

        // ------------------------------------------------------------------
        // In a real scenario, you would poll the sensors rapidly in a tighter 
        // inner loop (e.g., 100Hz) and calculate the average/peaks here.
        // For demonstration, we are simulating the statistically reduced data.
        // ------------------------------------------------------------------
        
        // Simulated Read: Vibration
        let current_peak_g = read_vibration_peak();
        let vib_status = if current_peak_g > VIBRATION_THRESHOLD_G {
            "threshold_breach".to_string()
        } else {
            "normal".to_string()
        };

        // Assemble the strictly typed payload
        let payload = SensorPayload {
            timestamp: Utc::now().to_rfc3339(),
            location: "Parivarthana Waste Management - Shredder B".to_string(),
            sensors: SensorReadings {
                vibration: VibrationData {
                    avg_g: 0.8,
                    peak_g: current_peak_g,
                    status: vib_status,
                },
                temperature: TemperatureData {
                    current_c: 52.4,
                    gradient_per_min: 1.2,
                },
                audio: AudioData {
                    dominant_freq_hz: 3400.0,
                    amplitude_db: 78.5,
                },
            },
        };

        // Serialize to JSON
        let json_string = serde_json::to_string(&payload)?;
        
        // Only publish if there's an anomaly, OR publish periodically (e.g., every 5 mins)
        // Here we publish every 5 seconds for testing purposes.
        println!("Publishing telemetry: {}", json_string);
        
        client
            .publish(TOPIC, QoS::AtLeastOnce, false, json_string)
            .await?;
    }
}

// Dummy function to simulate reading hardware
fn read_vibration_peak() -> f32 {
    // Replace this with actual I2C register reading math
    // e.g., reading X, Y, Z axes from an ADXL345, calculating magnitude.
    2.4 // Simulating a high vibration peak
}
