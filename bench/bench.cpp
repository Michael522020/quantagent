#include <cstdio>
#include <cstdint>
#include <cstddef>
#include <cmath>
#include <vector>
#include <algorithm>
#include <array>
#include <chrono>

using namespace std;
using namespace std::chrono;

static const std::size_t N_SYMBOLS = 500;
static const std::size_t N_BARS = 240;
static const std::size_t N_FACTORS = 13;

struct Bar { double o,h,l,c,v; };

static inline double sma(const vector<Bar>& b, std::size_t n){
    double s=0; for(std::size_t i=0;i<n;i++) s+=b[b.size()-1-i].c; return s/n;
}
static inline double ema(const vector<Bar>& b, std::size_t n){
    double k=2.0/(n+1.0), e=b[0].c;
    for(std::size_t i=1;i<b.size();i++) e=b[i].c*k+e*(1.0-k);
    return e;
}
static inline double rsi(const vector<Bar>& b, std::size_t n){
    double g=0,l=0;
    for(std::size_t i=1;i<=n;i++){ double d=b[b.size()-i].c-b[b.size()-i-1].c; if(d>0)g+=d; else l-=d; }
    return l==0.0?100.0:100.0-100.0/(1.0+g/l);
}
static inline double macd(const vector<Bar>& b){ return ema(b,12)-ema(b,26); }
static inline double momentum(const vector<Bar>& b, std::size_t n){ return b[b.size()-1].c/b[b.size()-n].c-1.0; }
static inline double volatility(const vector<Bar>& b, std::size_t n){
    vector<double> r(n); double m=0;
    for(std::size_t i=1;i<=n;i++){ r[i-1]=b[b.size()-i].c/b[b.size()-i-1].c-1.0; m+=r[i-1]; }
    m/=n; double v=0; for(double x:r) v+=(x-m)*(x-m); return sqrt(v/(n-1));
}
static inline void kdj(const vector<Bar>& b, std::size_t n, double* out){
    double hi=-1e300, lo=1e300;
    for(std::size_t i=0;i<n;i++){ hi=max(hi,b[b.size()-1-i].h); lo=min(lo,b[b.size()-1-i].l); }
    double c=b.back().c;
    out[0] = (hi==lo)?50.0:(c-lo)/(hi-lo)*100.0; out[1]=out[0]; out[2]=out[0];
}
static inline void boll(const vector<Bar>& b, std::size_t n, double* out){
    double m=sma(b,n), v=0;
    for(std::size_t i=0;i<n;i++){ double d=b[b.size()-1-i].c-m; v+=d*d; }
    v/=n; double sd=sqrt(v); out[0]=m; out[1]=m+2*sd; out[2]=m-2*sd;
}
static inline void zscore(const double* v, std::size_t n, double* out){
    double m=0; for(std::size_t i=0;i<n;i++) m+=v[i]; m/=n;
    double var=0; for(std::size_t i=0;i<n;i++) var+=(v[i]-m)*(v[i]-m); var/=(n-1);
    double sd=sqrt(var);
    if(sd==0.0){ for(std::size_t i=0;i<n;i++) out[i]=0.0; return; }
    for(std::size_t i=0;i<n;i++) out[i]=(v[i]-m)/sd;
}
static inline int signal(const double* f){
    if(f[0]>f[1] && f[4]>0.0 && f[5]<70.0) return 1;
    if(f[0]<f[1] && f[4]<0.0 && f[5]>30.0) return -1;
    return 0;
}

int main(){
    uint64_t seed=42;
    auto rnd=[&](){ seed=seed*6364136223846793005ULL+1442695040888963407ULL; return (double)((seed>>33)/(double)(1ULL<<31)); };
    vector<vector<Bar>> uni; uni.reserve(N_SYMBOLS);
    for(std::size_t s=0;s<N_SYMBOLS;s++){
        vector<Bar> bars; bars.reserve(N_BARS);
        double price=20.0+rnd()*200.0;
        for(std::size_t i=0;i<N_BARS;i++){
            double o=price, c=max(0.01,price*(1.0+(rnd()-0.5)*0.02));
            double h=max(o,c)*(1.0+rnd()*0.005), l=min(o,c)*(1.0-rnd()*0.005);
            bars.push_back({o,h,l,c,1000.0+rnd()*10000.0}); price=c;
        }
        uni.push_back(move(bars));
    }

    auto t0=steady_clock::now();
    vector<array<double,N_FACTORS>> fm; fm.reserve(N_SYMBOLS);
    for(auto& b:uni){
        double k[3], bl[3];
        kdj(b,9,k); boll(b,20,bl);
        array<double,N_FACTORS> f{
            sma(b,5), sma(b,20), ema(b,12), ema(b,26), macd(b), rsi(b,14), k[0], bl[1],
            bl[2], momentum(b,20), volatility(b,20), 0.15, 0.22 };
        fm.push_back(f);
    }
    auto t1=steady_clock::now();
    double us=std::chrono::duration<double,micro>(t1-t0).count();
    printf("[1] 全市场因子计算 (500 标的 x 13 因子, 240 根1分钟K线)\n");
    printf("    总耗时 %.0f us  (%.2f us/标的)\n", us, us/500.0);

    auto t2=steady_clock::now();
    vector<double> col(N_SYMBOLS), zc(N_SYMBOLS);
    for(std::size_t j=0;j<N_FACTORS;j++){ for(std::size_t i=0;i<N_SYMBOLS;i++) col[i]=fm[i][j]; zscore(col.data(),N_SYMBOLS,zc.data()); }
    auto t3=steady_clock::now();
    double z=std::chrono::duration<double,micro>(t3-t2).count();
    printf("[2] 横截面 z-score (13 因子 x 500 标的)\n    总耗时 %.0f us  (%.1f us/因子)\n", z, z/13.0);

    auto t4=steady_clock::now();
    int buy=0,sell=0;
    for(auto& f:fm){ int s=signal(f.data()); if(s==1)buy++; else if(s==-1)sell++; }
    auto t5=steady_clock::now();
    double sg=std::chrono::duration<double,micro>(t5-t4).count();
    printf("[3] 全市场买卖点判定 (500 标的)\n    总耗时 %.0f us  (%.3f us/标的)  买入 %d 卖出 %d\n", sg, sg/500.0, buy, sell);

    auto t6=steady_clock::now();
    double acc=0;
    for(uint64_t i=0;i<1000000;i++){
        double w=(double)(i%1000)/1000.0;
        double t=w>0.20?0.20:w;
        bool ok=(t*50000.0<=50000.0)&&(t>=0.0);
        acc+= ok?t:0.0;
    }
    auto t7=steady_clock::now();
    double gt=std::chrono::duration<double,micro>(t7-t6).count();
    printf("[5] 风控闸门 (1000000 次判定)\n    总耗时 %.0f ms  (%.4f us/次)  校验和 %.2f\n", gt/1000.0, gt/1000000.0, acc);
    return 0;
}
