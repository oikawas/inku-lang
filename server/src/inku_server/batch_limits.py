"""Registration limits for Web text batches, separate from prompt history."""

TEXT_LIMIT = 20_000
FILE_TEXT_LIMIT = 2_000_000
FILE_LINE_LIMIT = 20_000
FILE_WORK_LIMIT = 10_000
FILE_BYTE_LIMIT = 8_000_000
CONFIRM_WORK_COUNT = 100

BATCH_LIMITS = {
    "box_text": TEXT_LIMIT,
    "file_text": FILE_TEXT_LIMIT,
    "file_line": FILE_LINE_LIMIT,
    "file_works": FILE_WORK_LIMIT,
    "file_bytes": FILE_BYTE_LIMIT,
    "confirm_works": CONFIRM_WORK_COUNT,
}
