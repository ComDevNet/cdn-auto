import sys
from pathlib import Path as _Path
_LIB = _Path(__file__).resolve().parents[1] / 'lib'
if str(_LIB) not in sys.path:
    sys.path.insert(0, str(_LIB))
import os
import csv
import sys

from log_parse import parse_access_log_lines


def process_log_file(file_path):
    """Process a single log file and extract data."""
    with open(file_path, "r", encoding="utf-8") as log_file:
        lines = log_file.read().splitlines()
    return parse_access_log_lines(lines)


def save_processed_log_file(folder_path, file_path, log_data):
    """Save the processed log data to a CSV file."""
    # Ensure the processed folder exists
    os.makedirs(folder_path, exist_ok=True)

    # Save the processed log file
    processed_file_path = os.path.join(
        folder_path, f"{os.path.splitext(os.path.basename(file_path))[0]}.csv"
    )
    with open(processed_file_path, "w", encoding="utf-8", newline="") as output_file:
        csv_writer = csv.writer(output_file)
        csv_writer.writerow(
            [
                "IP Address",
                "Access Date",
                "Module Viewed",
                "Status Code",
                "Data Saved (GB)",
                "Device Used",
                "Browser Used",
            ]
        )
        csv_writer.writerows(log_data)


def create_master_csv(folder_path, all_log_data):
    """Create a master CSV file combining all log data."""
    master_csv_path = os.path.join(folder_path, "summary.csv")

    # Create the folder if it doesn't exist
    os.makedirs(folder_path, exist_ok=True)

    # Write data to the master CSV
    with open(master_csv_path, "w", encoding="utf-8", newline="") as master_csv:
        csv_writer = csv.writer(master_csv)
        csv_writer.writerow(
            [
                "IP Address",
                "Access Date",
                "Module Viewed",
                "Status Code",
                "Data Saved (GB)",
                "Device Used",
                "Browser Used",
            ]
        )

        for log_data in all_log_data:
            csv_writer.writerows(log_data)


if __name__ == "__main__":
    # Get the folder to process from command-line arguments
    selected_folder = sys.argv[1]
    folder_path = os.path.join("00_DATA", selected_folder)
    processed_folder_path = os.path.join("00_DATA", "00_PROCESSED", selected_folder)

    # Check if the folder exists
    if not os.path.exists(folder_path):
        print(f"Error: Folder '{folder_path}' does not exist.")
        sys.exit(1)

    all_log_data = []
    total_files = sum(len(files) for _, _, files in os.walk(folder_path))
    processed_files = 0

    # Process each log file in the folder
    for root, _, files in os.walk(folder_path):
        for file in files:
            if file.endswith(".log"):
                file_path = os.path.join(root, file)
                log_data = process_log_file(file_path)

                # Save the processed log file
                save_processed_log_file(processed_folder_path, file_path, log_data)
                all_log_data.append(log_data)

                # Update progress
                processed_files += 1
                progress = (processed_files / total_files) * 100
                print(
                    f"\rProcessing files: {processed_files}/{total_files} [{int(progress)}%]",
                    end="",
                    flush=True,
                )

    # Create the master summary CSV
    create_master_csv(processed_folder_path, all_log_data)

    print("\nProcessing completed. All log files have been processed.")
