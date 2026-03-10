import { ResponsiveContainer, AreaChart, Area, XAxis, YAxis, CartesianGrid, Tooltip } from 'recharts';
import { useState, useEffect } from 'react';
import './Traffic.css';

const data = [
    { time: '10:00', upload: 400, download: 2400 },
    { time: '10:05', upload: 300, download: 1398 },
    { time: '10:10', upload: 200, download: 9800 },
    { time: '10:15', upload: 278, download: 3908 },
    { time: '10:20', upload: 189, download: 4800 },
    { time: '10:25', upload: 239, download: 3800 },
    { time: '10:30', upload: 349, download: 4300 },
];

export default function Traffic() {
    const [trafficData, setTrafficData] = useState(data);

    // Mock real-time updates
    useEffect(() => {
        const interval = setInterval(() => {
            setTrafficData(prev => {
                const newData = [...prev.slice(1)];
                const lastTime = prev[prev.length - 1].time;
                const [h, m] = lastTime.split(':').map(Number);
                const nextM = (m + 5) % 60;
                const nextH = nextM === 0 ? (h + 1) % 24 : h;

                newData.push({
                    time: `${nextH.toString().padStart(2, '0')}:${nextM.toString().padStart(2, '0')}`,
                    upload: Math.floor(Math.random() * 1000),
                    download: Math.floor(Math.random() * 5000)
                });
                return newData;
            });
        }, 3000);
        return () => clearInterval(interval);
    }, []);

    return (
        <div className="traffic-container animate-fade-in">
            <div className="traffic-header">
                <h1>Network Traffic</h1>
                <div className="traffic-stats">
                    <div className="stat">⬆️ 1.2 GB Total</div>
                    <div className="stat">⬇️ 14.5 GB Total</div>
                </div>
            </div>

            <div className="chart-wrapper">
                <ResponsiveContainer width="100%" height="100%">
                    <AreaChart data={trafficData} margin={{ top: 10, right: 30, left: 0, bottom: 0 }}>
                        <defs>
                            <linearGradient id="colorDown" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="5%" stopColor="#3FB950" stopOpacity={0.3} />
                                <stop offset="95%" stopColor="#3FB950" stopOpacity={0} />
                            </linearGradient>
                            <linearGradient id="colorUp" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="5%" stopColor="#58A6FF" stopOpacity={0.3} />
                                <stop offset="95%" stopColor="#58A6FF" stopOpacity={0} />
                            </linearGradient>
                        </defs>
                        <XAxis dataKey="time" stroke="var(--text-muted)" fontSize={12} tickMargin={10} />
                        <YAxis stroke="var(--text-muted)" fontSize={12} tickFormatter={(val) => `${val} KB/s`} />
                        <CartesianGrid strokeDasharray="3 3" stroke="var(--border-color)" vertical={false} />
                        <Tooltip
                            contentStyle={{ backgroundColor: 'var(--bg-card)', borderColor: 'var(--border-color)', borderRadius: '8px' }}
                            itemStyle={{ color: 'var(--text-main)' }}
                        />
                        <Area type="monotone" dataKey="download" stroke="#3FB950" fillOpacity={1} fill="url(#colorDown)" name="Download" />
                        <Area type="monotone" dataKey="upload" stroke="#58A6FF" fillOpacity={1} fill="url(#colorUp)" name="Upload" />
                    </AreaChart>
                </ResponsiveContainer>
            </div>
        </div>
    );
}
