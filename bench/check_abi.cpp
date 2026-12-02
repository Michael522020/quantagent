#include <cstdio>
#include <cstddef>
extern "C" void zscale_asm(const double* in, double* out, std::size_t n, const double* params);
int main(){
    double in[4]={1.0,2.0,3.0,4.0}, out[4]={0}, params[2]={10.0,2.0};
    zscale_asm(in,out,4,params);
    printf("期望: -4.5 -4 -3.5 -3\n实际: ");
    for(int i=0;i<4;i++) printf("%g ",out[i]);
    printf("\n");
    return 0;
}
