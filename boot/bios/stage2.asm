; NEURO-X GENESIS — Stage-2: E820, VBE LFB, load kernel, long mode, BootInfo
BITS 16
ORG 0x8000

KERNEL_LBA      equ 64
KERNEL_SECTORS  equ 768          ; 384 KiB max (persist + learning)
KERNEL_SEG      equ 0x1000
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

mov si, msg_b00
call print
call serial_print

; E820 -> 0x9000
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

; Load kernel to 0x10000 in chunks
mov word [sectors_left], KERNEL_SECTORS
mov dword [next_lba], KERNEL_LBA
mov word [load_off], 0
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
    shl ax, 5
    add [load_seg], ax
    jmp .load_loop
.load_done:

mov si, msg_b02
call print
call serial_print

; --- VBE linear framebuffer (prefer 32bpp modes) ---
mov word [fb_width], 0
mov dword [fb_base], 0
mov ax, 0x0118          ; 1024x768x32 (QEMU)
call try_vbe_mode
jnc .vbe_ok
mov ax, 0x0117          ; 1024x768x24/16 fallback
call try_vbe_mode
jnc .vbe_ok
mov ax, 0x0115          ; 800x600x32/24
call try_vbe_mode
jnc .vbe_ok
mov ax, 0x0112          ; 640x480x24
call try_vbe_mode
.vbe_ok:
mov si, msg_vbe
call serial_print

; Probe boot medium: NIXN @ MBR 440 + MNXN @ LBA 2048 → Installed, else Live.
; Uses INT13 on the firmware boot disk only (not "first other disk with NX").
mov word [boot_flags], 0
mov word [dap_count], 1
mov word [dap_off], 0
mov word [dap_seg], 0x700          ; buffer @ 0x7000
mov dword [dap_lba], 0
mov dword [dap_lba+4], 0
mov si, dap
mov dl, [boot_disk]
mov ah, 0x42
int 0x13
jc .boot_live
cmp dword [0x7000 + 440], 0x4E58494E  ; 'NIXN' LE
jne .boot_live
cmp word [0x7000 + 510], 0xAA55
jne .boot_live
cmp byte [0x7000 + 450], 0xDA
jne .boot_live
mov dword [dap_lba], 2048
mov si, dap
mov dl, [boot_disk]
mov ah, 0x42
int 0x13
jc .boot_live
cmp dword [0x7000], 0x4E584E4D       ; 'MNXN' LE
jne .boot_live
mov word [boot_flags], 1             ; bit0 = INSTALLED
mov si, msg_inst
call serial_print
jmp .boot_mode_done
.boot_live:
mov si, msg_live
call serial_print
.boot_mode_done:

; A20
mov ax, 0x2401
int 0x15
in al, 0x92
or al, 2
and al, 0xFE
out 0x92, al

; Long mode check
mov eax, 0x80000000
cpuid
cmp eax, 0x80000001
jb cpu_fail
mov eax, 0x80000001
cpuid
test edx, 1 << 29
jz cpu_fail

; Page tables: identity-map 4 GiB with 2MiB pages (covers QEMU VBE @ 0xFD000000)
cli
xor ax, ax
mov es, ax
mov di, 0xA000
mov cx, 0x1800 / 4
xor eax, eax
rep stosd

mov dword [0xA000], 0xB003          ; PML4[0] -> PDPT
; PDPT[0..3] -> PDs at 0xC000,0xD000,0xE000,0xF000
mov dword [0xB000], 0xC003
mov dword [0xB008], 0xD003
mov dword [0xB010], 0xE003
mov dword [0xB018], 0xF003

mov di, 0xC000
mov eax, 0x83
mov cx, 512*4
.map_all:
    mov [di], eax
    add di, 8
    add eax, 0x200000
    loop .map_all

lgdt [gdt_desc]
mov eax, cr4
or eax, 1 << 5
mov cr4, eax
mov eax, 0xA000
mov cr3, eax
mov ecx, 0xC0000080
rdmsr
or eax, 1 << 8
wrmsr
mov eax, cr0
or eax, 0x80000001
mov cr0, eax
jmp 0x08:long_entry

; AX = mode number (e.g. 0x115). Sets LFB bit. CF clear on success.
try_vbe_mode:
    pusha
    mov [want_mode], ax
    ; Mode info to 0x7000
    mov cx, ax
    mov ax, 0x4F01
    mov di, 0x7000
    int 0x10
    cmp ax, 0x004F
    jne .fail
    ; Require LFB support (attributes bit 7) and >=16bpp
    mov ax, [0x7000]
    test ax, 0x80
    jz .fail
    mov al, [0x7000 + 25]
    cmp al, 24
    jb .fail
    ; Set mode with LFB (bit 14)
    mov bx, [want_mode]
    or bx, 0x4000
    mov ax, 0x4F02
    int 0x10
    cmp ax, 0x004F
    jne .fail
    ; Save geometry
    mov ax, [0x7000 + 18]
    mov [fb_width], ax
    mov ax, [0x7000 + 20]
    mov [fb_height], ax
    mov ax, [0x7000 + 16]
    mov [fb_pitch], ax
    movzx eax, byte [0x7000 + 25]
    mov [fb_bpp], eax
    mov eax, [0x7000 + 40]
    mov [fb_base], eax
    popa
    clc
    ret
.fail:
    popa
    stc
    ret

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
.p: lodsb
    test al, al
    jz .pd
    mov ah, 0x0E
    xor bx, bx
    int 0x10
    jmp .p
.pd: popa
    ret

serial_print:
    pusha
.sp: lodsb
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
.spd: popa
    ret

BITS 64
long_entry:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax
    mov rsp, 0x90000

    mov rsi, 0x10000
    mov rdi, KERNEL_DEST
    mov rcx, KERNEL_SECTORS * 512 / 8
    rep movsq

    ; BootInfo @ 0x5000 — must match kernel boot_info.rs layout
    mov rdi, 0x5000
    mov rcx, 256
    xor rax, rax
    rep stosq

    mov dword [0x5000], 0x4E584249
    mov word  [0x5004], 1
    movzx eax, word [boot_flags]
    mov word  [0x5006], ax              ; flags: bit0 = INSTALLED
    mov dword [0x5008], 128
    movzx eax, word [boot_flags]
    mov dword [0x500C], eax             ; boot_mode: 0=Live 1=Installed
    movzx eax, word [e820_count]
    mov dword [0x5010], eax
    mov dword [0x5014], 24
    mov qword [0x5018], 0x9000
    ; framebuffer
    mov eax, [fb_base]
    mov dword [0x5020], eax
    mov dword [0x5024], 0
    movzx eax, word [fb_width]
    mov dword [0x5028], eax
    movzx eax, word [fb_height]
    mov dword [0x502C], eax
    movzx eax, word [fb_pitch]
    mov dword [0x5030], eax
    mov eax, [fb_bpp]
    mov dword [0x5034], eax          ; format = bpp
    mov qword [0x5038], KERNEL_DEST
    mov qword [0x5040], KERNEL_DEST + KERNEL_SECTORS * 512
    movzx eax, byte [boot_disk]
    mov byte [0x5048], al

    mov rdi, 0x5000
    mov rax, KERNEL_DEST
    jmp rax

BITS 16
align 16
gdt:
    dq 0
    dq 0x00AF9A000000FFFF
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
boot_flags: dw 0
e820_count: dw 0
sectors_left: dw 0
next_lba: dd 0
load_off: dw 0
load_seg: dw 0
want_mode: dw 0
fb_width: dw 0
fb_height: dw 0
fb_pitch: dw 0
fb_bpp: dd 0
fb_base: dd 0

msg_b00: db "B00 firmware entry", 13, 10, 0
msg_b01: db "B01 boot disk ok", 13, 10, 0
msg_b02: db "B02 kernel image loaded", 13, 10, 0
msg_vbe: db "B02b VBE framebuffer", 13, 10, 0
msg_live: db "B02c boot mode LIVE", 13, 10, 0
msg_inst: db "B02c boot mode INSTALLED", 13, 10, 0
msg_kfail: db "NX: kernel read failed", 13, 10, 0
msg_cfail: db "NX: CPU long mode unavailable", 13, 10, 0
