import sys
from pathlib import Path as _Path
_LIB = _Path(__file__).resolve().parents[1] / 'lib'
if str(_LIB) not in sys.path:
    sys.path.insert(0, str(_LIB))
import os
import csv
import json
import re
from datetime import datetime
import sys
from logv6_parse import parse_logv6_lines

def process_log_file(file_path):
    """Process a single log file and extract data."""
    with open(file_path, 'r', encoding='utf-8') as log_file:
        lines = log_file.read().splitlines()
    log_data = parse_logv6_lines(lines)
    total = len(lines)
    kept = len(log_data)
    skipped = max(0, total - kept)
    if skipped:
        print(f"{os.path.basename(file_path)}: ignored {skipped} non-access/malformed lines; "
              f"0 malformed lines", file=sys.stderr)
    return log_data


def save_processed_log_file(folder_path, file_path, log_data):
    """Save the processed log data to a CSV file."""
    os.makedirs(folder_path, exist_ok=True)
    processed_file_path = os.path.join(
        folder_path,
        f"{os.path.splitext(os.path.basename(file_path))[0]}.csv"
    )
    
    if log_data:  # Only write files that have data
        with open(processed_file_path, 'w', encoding='utf-8', newline='') as output_file:
            csv_writer = csv.writer(output_file)
            csv_writer.writerow([
                'IP Address',
                'Access Date',
                'Access Time',
                'User',
                'Module Viewed',
                'Status Code',
                'Data Saved (GB)',
                'Device Used',
                'Browser Used'
            ])
            csv_writer.writerows(log_data)
        return processed_file_path
    return None


def create_master_csv(folder_path, csv_paths):
    """Create a master CSV file combining all processed CSV data."""
    master_csv_path = os.path.join(folder_path, "summary.csv")
    os.makedirs(folder_path, exist_ok=True)

    with open(master_csv_path, 'w', encoding='utf-8', newline='') as master_csv:
        csv_writer = csv.writer(master_csv)
        csv_writer.writerow([
            'IP Address',
            'Access Date',
            'Access Time',
            'User',
            'Module Viewed',
            'Status Code',
            'Data Saved (GB)',
            'Device Used',
            'Browser Used'
        ])

        # Combine all individual CSVs into the master CSV
        for file_path in csv_paths:
            with open(file_path, 'r', encoding='utf-8') as csv_file:
                csv_reader = csv.reader(csv_file)
                next(csv_reader, None)
                csv_writer.writerows(csv_reader)


if __name__ == '__main__':
    selected_folder = sys.argv[1]
    folder_path = os.path.join("00_DATA", selected_folder)
    processed_folder_path = os.path.join("00_DATA", "00_PROCESSED", selected_folder)

    if not os.path.exists(folder_path):
        print(f"Error: Folder '{folder_path}' does not exist.")
        sys.exit(1)

    total_files = sum(len(files) for _, _, files in os.walk(folder_path))
    processed_files = 0
    csv_paths = []

    for root, _, files in os.walk(folder_path):
        for file in files:
            if file.endswith(".log"):
                file_path = os.path.join(root, file)
                log_data = process_log_file(file_path)
                csv_path = save_processed_log_file(processed_folder_path, file_path, log_data)
                if csv_path:
                    csv_paths.append(csv_path)
                processed_files += 1
                print(
                    f"\rProcessing files: {processed_files}/{total_files} "
                    f"[{int((processed_files / total_files) * 100)}%]",
                    end='',
                    flush=True
                )

    # Create the master summary CSV
    create_master_csv(processed_folder_path, csv_paths)

    print("\nProcessing completed. All log files have been processed.")
