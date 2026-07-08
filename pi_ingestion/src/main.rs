use chrono::Utc;
use rppal::gpio::Gpio;
use rumqttc::{AsyncClient, MqttOptions, QoS};
use serde::{Deserialize, Serialize};
use simple_dht11::dht11::Dht11;
use std::time::Duration;
use tokio::time;

// ==========================================
// 1. Define the JSON Schema using Serde
// ==========================================
#[derive(Serialize, Deserialize, Debug)]
struct VibrationData {
    event_count: u32,
    status: String,
}

#[derive(Serialize, Deserialize, Debug)]
struct TemperatureData {
    current_c: f32,
    humidity_percent: f32,
}

#[derive(Serialize, Deserialize, Debug)]
struct AudioData {
    noise_events_count: u32,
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

// GPIO Pins (BCM numbering)
const VIBRATION_PIN: u8 = 17;
const AUDIO_PIN: u8 = 27;
const DHT11_PIN: u8 = 22;

const VIBRATION_THRESHOLD_EVENTS: u32 = 10; // Number of high reads in 5 seconds to be considered anomalous

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Starting Rust Ingestion Node on Raspberry Pi Zero W...");

    // ==========================================
    // 3. Setup MQTT Client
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
    // 4. Setup Hardware Sensors (rppal)
    // ==========================================
    let gpio = Gpio::new()?;
    let vibration_sensor = gpio.get(VIBRATION_PIN)?.into_input();
    let audio_sensor = gpio.get(AUDIO_PIN)?.into_input();
    let mut dht11 = Dht11::new(DHT11_PIN);

    println!("Hardware initialized. Starting 5-second telemetry loop...");

    let mut polling_interval = time::interval(Duration::from_millis(50)); // Poll every 50ms

    let mut vib_event_count = 0;
    let mut audio_event_count = 0;
    let mut ticks = 0;

    // ==========================================
    // 5. Main Ingestion & Aggregation Loop
    // ==========================================
    loop {
        polling_interval.tick().await;
        
        // Fast polling for digital thresholds
        if vibration_sensor.is_high() {
            vib_event_count += 1;
        }
        
        if audio_sensor.is_high() {
            audio_event_count += 1;
        }

        ticks += 1;

        // Every 100 ticks (5 seconds), aggregate and send data
        if ticks >= 100 {
            // Read temperature (slow operation, do it once per 5 seconds)
            let reading = dht11.get_reading();
            let t_curr = reading.temperature;
            let h_curr = reading.humidity;

            let vib_status = if vib_event_count > VIBRATION_THRESHOLD_EVENTS {
                "threshold_breach".to_string()
            } else {
                "normal".to_string()
            };

            let payload = SensorPayload {
                timestamp: Utc::now().to_rfc3339(),
                location: "Parivarthana Waste Management - Shredder B".to_string(),
                sensors: SensorReadings {
                    vibration: VibrationData {
                        event_count: vib_event_count,
                        status: vib_status,
                    },
                    temperature: TemperatureData {
                        current_c: t_curr,
                        humidity_percent: h_curr,
                    },
                    audio: AudioData {
                        noise_events_count: audio_event_count,
                    },
                },
            };

            let json_string = serde_json::to_string(&payload)?;
            println!("Publishing telemetry: {}", json_string);
            
            client
                .publish(TOPIC, QoS::AtLeastOnce, false, json_string)
                .await?;

            // Reset counters
            vib_event_count = 0;
            audio_event_count = 0;
            ticks = 0;
        }
    }
}
