; x86-64 汇编热路径：z-score 缩放（标量 SSE2）
; Win64 ABI（纯整数传参，避免浮点参数槽位歧义）:
;   rcx = in, rdx = out, r8 = n, r9 = pointer to {mean, sd} 数组
section .text
global zscale_asm
zscale_asm:
    test r8, r8
    jle .done
    movsd xmm0, [r9]            ; mean
    movsd xmm1, [r9+8]          ; sd
    mov r10, 0
.loop:
    movsd xmm2, [rcx + r10*8]
    subsd xmm2, xmm0
    divsd xmm2, xmm1
    movsd [rdx + r10*8], xmm2
    inc r10
    cmp r10, r8
    jl .loop
.done:
    ret
