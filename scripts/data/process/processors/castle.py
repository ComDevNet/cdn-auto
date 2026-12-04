import sys
from pathlib import Path as _Path
_LIB = _Path(__file__).resolve().parents[1] / 'lib'
if str(_LIB) not in sys.path:
    sys.path.insert(0, str(_LIB))
import os
import csv
import sys
from typing import Iterator

from castle_parse import parse_castle_line


def process_log_file(file_path: str, error_log_path: str = None) -> Iterator[list]:
    """Processes a log file line-by-line and yields structured data rows."""
    error_log = open(error_log_path, 'a', encoding='utf-8') if error_log_path else None
    with open(file_path, 'r', encoding='utf-8') as log_file:
        for line_number, line in enumerate(log_file, start=1):
            row = parse_castle_line(line)
            if row is None:
                if error_log and line.strip():
                    error_log.write(f"[Parse Error] Line {line_number}: {line}
")
                continue
            yield row
    if error_log:
        error_log.close()


def main():
    """
    Main function to process log files from a specified folder.
    """
    if len(sys.argv) < 2:
        print("Error: Please provide the source folder name as an argument.")
        print(f"Usage: python {sys.argv[0]} <folder_name>")
        sys.exit(1)

    selected_folder = sys.argv[1]
    source_folder = os.path.join("00_DATA", selected_folder)
    processed_folder = os.path.join("00_DATA", "00_PROCESSED", selected_folder)
    error_log_path = os.path.join(processed_folder, "error_log.txt")

    if not os.path.exists(source_folder):
        print(f"Error: Source folder '{source_folder}' not found.")
        sys.exit(1)

    os.makedirs(processed_folder, exist_ok=True)

    log_files = [
        os.path.join(root, file)
        for root, _, files in os.walk(source_folder)
        for file in files if file.endswith(".log")
    ]

    total_files = len(log_files)
    if total_files == 0:
        print("No .log files found to process.")
        return

    print(f"Found {total_files} log file(s). Starting processing...")

    master_summary_path = os.path.join(processed_folder, "summary.csv")
    csv_header = [
        'IP Address', 'Access Date', 'Access Time', 'Module Viewed',
        'Location Viewed', 'Status Code', 'Data Saved (GB)',
        'Device Used', 'Browser Used'
    ]

    total_rows_written = 0

    with open(master_summary_path, 'w', encoding='utf-8', newline='') as master_file:
        master_writer = csv.writer(master_file)
        master_writer.writerow(csv_header)

        processed_files = 0
        for file_path in log_files:
            base_filename = os.path.splitext(os.path.basename(file_path))[0]
            output_path = os.path.join(processed_folder, f"{base_filename}.csv")

            with open(output_path, 'w', encoding='utf-8', newline='') as individual_file:
                individual_writer = csv.writer(individual_file)
                individual_writer.writerow(csv_header)

                row_count = 0
                for row in process_log_file(file_path, error_log_path=error_log_path):
                    individual_writer.writerow(row)
                    master_writer.writerow(row)
                    row_count += 1
                total_rows_written += row_count

            processed_files += 1
            progress = int((processed_files / total_files) * 100)
            bar_length = 50
            filled_length = int(bar_length * progress // 100)
            bar = '=' * filled_length + '-' * (bar_length - filled_length)
            print(f"\rProcessing: {progress}% |{bar}|", end='')

    print("\n\nProcessing completed successfully.")
    print(f"Processed {total_files} files, {total_rows_written} total rows.")
    print(f"All processed data saved in: {processed_folder}")
    print(f"Master summary created at: {master_summary_path}")
    print(f"Errors (if any) logged to: {error_log_path}")


if __name__ == '__main__':
    main()