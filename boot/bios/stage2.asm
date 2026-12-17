; NEURO-X GENESIS — Stage-2: E820, load kernel, long mode, BootInfo
BITS 16
ORG 0x8000

KERNEL_LBA      equ 64
KERNEL_SECTORS  equ 256          ; 128 KiB max load
KERNEL_SEG      equ 0x1000       ; temporary low buffer 0x10000
KERNEL_DEST     equ 0x100000

cli
xor ax, ax
mov ds, ax
mov es, ax
mov ss, ax
mov sp, 0x7C00
cld
sti
mov [boot_disk], dl

; serial B00
mov si, msg_b00
call print
call serial_print

; text mode
mov ax, 0x0003
int 0x10

; E820 map -> 0x9000
xor ebx, ebx
mov di, 0x9000
mov word [e820_count], 0
.e820_loop:
    mov eax, 0xE820
    mov edx, 0x534D4150
    mov ecx, 24
    mov dword [di + 20], 1
    int 0x15
    jc .e820_done
    cmp eax, 0x534D4150
    jne .e820_done
    cmp ecx, 20
    jb .e820_done
    add di, 24
    inc word [e820_count]
    cmp word [e820_count], 64
    jae .e820_done
    test ebx, ebx
    jnz .e820_loop
.e820_done:

mov si, msg_b01
call print
call serial_print

; Load kernel sectors to 0x10000 then copy to 1MiB after protected mode
; BIOS can only easily load below 1MiB — load in chunks to 0x10000
mov word [sectors_left], KERNEL_SECTORS
mov dword [next_lba], KERNEL_LBA
mov word [load_off], 0x0000
mov word [load_seg], KERNEL_SEG

.load_loop:
    cmp word [sectors_left], 0
    je .load_done
    mov ax, [sectors_left]
    cmp ax, 64
    jbe .chunk_ok
    mov ax, 64
.chunk_ok:
    mov [dap_count], ax
    mov ax, [load_off]
    mov [dap_off], ax
    mov ax, [load_seg]
    mov [dap_seg], ax
    mov eax, [next_lba]
    mov [dap_lba], eax
    mov dword [dap_lba+4], 0

    mov si, dap
    mov dl, [boot_disk]
    mov ah, 0x42
    int 0x13
    jc kernel_fail

    movzx eax, word [dap_count]
    sub [sectors_left], ax
    add [next_lba], eax
    ; advance buffer by sectors*512
    shl ax, 5          ; sectors * 32 paragraphs? 512/16=32
    add [load_seg], ax
    jmp .load_loop
.load_done:

mov si, msg_b02
call print
call serial_print

; Enable A20
mov ax, 0x2401
int 0x15
in al, 0x92
or al, 2
and al, 0xFE
out 0x92, al

; Check long mode
mov eax, 0x80000000
cpuid
cmp eax, 0x80000001
jb cpu_fail
mov eax, 0x80000001
cpuid
test edx, 1 << 29
jz cpu_fail

; Build identity map: PML4@0xA000, PDPT@0xB000, PD@0xC000 (2MiB pages, 1GiB)
cli
xor ax, ax
mov es, ax
mov di, 0xA000
mov cx, 0xC00
xor eax, eax
rep stosd

; PML4[0] -> PDPT | PRESENT|RW
mov dword [0xA000], 0xB003
; PDPT[0] -> PD | PRESENT|RW
mov dword [0xB000], 0xC003
; PD: 512 x 2MiB pages
mov di, 0xC000
mov eax, 0x83          ; PRESENT|RW|PS
mov cx, 512
.map_pd:
    mov [di], eax
    add di, 8
    add eax, 0x200000
    loop .map_pd

; Load GDT
lgdt [gdt_desc]

; Enter protected mode briefly then long mode
mov eax, cr4
or eax, 1 << 5         ; PAE
mov cr4, eax
mov eax, 0xA000
mov cr3, eax
mov ecx, 0xC0000080
rdmsr
or eax, 1 << 8         ; LME
wrmsr
mov eax, cr0
or eax, 0x80000001     ; PG|PE
mov cr0, eax
jmp 0x08:long_entry

kernel_fail:
    mov si, msg_kfail
    jmp die
cpu_fail:
    mov si, msg_cfail
die:
    call print
    call serial_print
    cli
.hlt: hlt
    jmp .hlt

print:
    pusha
.p:
    lodsb
    test al, al
    jz .pd
    mov ah, 0x0E
    xor bx, bx
    int 0x10
    jmp .p
.pd:
    popa
    ret

serial_print:
    pusha
.sp:
    lodsb
    test al, al
    jz .spd
    mov ah, al
.wait:
    mov dx, 0x3FD
    in al, dx
    test al, 0x20
    jz .wait
    mov al, ah
    mov dx, 0x3F8
    out dx, al
    jmp .sp
.spd:
    popa
    ret

; --- 32/64-bit ---
BITS 64
long_entry:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax
    mov rsp, 0x90000

    ; Copy kernel from 0x10000 -> 0x100000
    mov rsi, 0x10000
    mov rdi, KERNEL_DEST
    mov rcx, KERNEL_SECTORS * 512
    shr rcx, 3
    rep movsq

    ; Fill BootInfo at 0x5000
    mov rdi, 0x5000
    mov rcx, 256
    xor rax, rax
    rep stosq

    mov dword [0x5000], 0x4E584249        ; magic NXBI
    mov word  [0x5004], 1                 ; abi
    mov word  [0x5006], 0                 ; flags
    mov dword [0x5008], 128               ; total_length
    mov dword [0x500C], 1                 ; legacy
    movzx eax, word [e820_count]
    mov dword [0x5010], eax
    mov dword [0x5014], 24
    mov qword [0x5018], 0x9000            ; e820 ptr
    mov qword [0x5040], KERNEL_DEST
    mov qword [0x5048], KERNEL_DEST + KERNEL_SECTORS * 512
    movzx eax, byte [boot_disk]
    mov byte [0x5050], al

    mov rdi, 0x5000                       ; BootInfo*
    mov rax, KERNEL_DEST
    jmp rax

BITS 16
align 16
gdt:
    dq 0
    ; 0x08 code
    dq 0x00AF9A000000FFFF
    ; 0x10 data
    dq 0x00AF92000000FFFF
gdt_desc:
    dw gdt_end - gdt - 1
    dd gdt
gdt_end:

align 16
dap:
    db 0x10, 0
dap_count: dw 0
dap_off:   dw 0
dap_seg:   dw 0
dap_lba:   dq 0

boot_disk: db 0
e820_count: dw 0
sectors_left: dw 0
next_lba: dd 0
load_off: dw 0
load_seg: dw 0

msg_b00: db "B00 firmware entry", 13, 10, 0
msg_b01: db "B01 boot disk ok", 13, 10, 0
msg_b02: db "B02 kernel image loaded", 13, 10, 0
msg_kfail: db "NX: kernel read failed", 13, 10, 0
msg_cfail: db "NX: CPU long mode unavailable", 13, 10, 0
