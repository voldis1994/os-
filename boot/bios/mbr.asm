; NEURO-X GENESIS — Stage-1 MBR (Legacy BIOS)
; Loads stage2 from LBA 1 (63 sectors) to 0x8000 and jumps there.
BITS 16
ORG 0x7C00

cli
jmp 0x0000:start

start:
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    cld
    sti
    mov [boot_disk], dl

    ; INT13h extensions present?
    mov ax, 0x4100
    mov bx, 0x55AA
    int 0x13
    jc fail
    cmp bx, 0xAA55
    jne fail
    test cx, 1
    jz fail

    mov si, dap_stage2
    mov dl, [boot_disk]
    mov ah, 0x42
    int 0x13
    jc fail

    mov dl, [boot_disk]
    jmp 0x0000:0x8000

fail:
    mov si, msg_fail
.print:
    lodsb
    test al, al
    jz .halt
    mov ah, 0x0E
    xor bx, bx
    int 0x10
    jmp .print
.halt:
    cli
    hlt
    jmp .halt

dap_stage2:
    db 0x10
    db 0
    dw 63                 ; sectors
    dw 0x8000             ; offset
    dw 0x0000             ; segment
    dq 1                  ; LBA

boot_disk: db 0
msg_fail: db "NX: BIOS disk read failed", 13, 10, 0

times 440-($-$$) db 0
dd 0x4E585553             ; 'SUXN' disk signature (installer marker)
dw 0
; Partition table: empty for raw bootable image (whole-disk boot)
times 64 db 0
dw 0xAA55
