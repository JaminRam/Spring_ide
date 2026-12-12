from statistics import mean

# Sample readings from a temperature sensor
samples = [21.4, 21.6, 22.1, 22.3]

for index, value in enumerate(samples, start=1):
    print(f"Sensor {index}   {value:.1f} °C")

print(f"Average    {mean(samples):.2f} °C")
