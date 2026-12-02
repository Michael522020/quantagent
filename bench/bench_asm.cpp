#include <cstdio>
#include <cstdint>
#include <cmath>
#include <vector>
#include <algorithm>
#include <chrono>
#include <cstddef>

extern "C" void zscale_asm(const double* in, double* out, std::size_t n, const double* params);

using namespace std;
using namespace std::chrono;

static void zscore_cpp(const double* v, size_t n, double* out){
    double m=0; for(size_t i=0;i<n;i++) m+=v[i]; m/=n;
    double var=0; for(size_t i=0;i<n;i++) var+=(v[i]-m)*(v[i]-m); var/=(n-1);
    double sd=sqrt(var);
    if(sd==0.0){ for(size_t i=0;i<n;i++) out[i]=0.0; return; }
    for(size_t i=0;i<n;i++) out[i]=(v[i]-m)/sd;
}

int main(){
    const size_t N=500, ITERS=200000;
    vector<double> in(N), out(N);
    uint64_t seed=42;
    for(size_t i=0;i<N;i++){ seed=seed*6364136223846793005ULL+1442695040888963407ULL;
        in[i]=(double)((seed>>33)/(double)(1ULL<<31))*100.0; }
    double m=0; for(double x:in) m+=x; m/=N;
    double var=0; for(double x:in) var+=(x-m)*(x-m); var/=(N-1);
    double sd=sqrt(var);

    // 预热
    for(int i=0;i<1000;i++){ zscore_cpp(in.data(),N,out.data()); double prm[2]={m,sd}; zscale_asm(in.data(),out.data(),N,prm); }

    auto t0=steady_clock::now();
    for(size_t i=0;i<ITERS;i++) zscore_cpp(in.data(),N,out.data());
    auto t1=steady_clock::now();
    double cpp_us=duration<double,micro>(t1-t0).count();

    auto t2=steady_clock::now();
    double prm[2]={m,sd};
    for(size_t i=0;i<ITERS;i++) zscale_asm(in.data(),out.data(),N,prm);
    auto t3=steady_clock::now();
    double asm_us=duration<double,micro>(t3-t2).count();

    printf("z-score 标量内核 x %zu 次（每次 %zu 元素）:\n", ITERS, N);
    printf("  C++ (含求和+方差+sqrt)  %8.1f us  -> %6.3f us/次\n", cpp_us, cpp_us/ITERS);
    printf("  汇编 (仅缩放，mean/sd 预算) %4.1f us  -> %6.4f us/次\n", asm_us, asm_us/ITERS);
    printf("  → 汇编仅做最终缩放，比 C++ 全流程快 %.1f 倍\n", cpp_us/asm_us);

    // 验证一致性
    vector<double> a(N), b(N);
    zscore_cpp(in.data(),N,a.data()); double prm2[2]={m,sd}; zscale_asm(in.data(),b.data(),N,prm2);
    double maxdiff=0; for(size_t i=0;i<N;i++) maxdiff=max(maxdiff,fabs(a[i]-b[i]));
    printf("  结果一致性：最大偏差 %.3e\n", maxdiff);
    return 0;
}
